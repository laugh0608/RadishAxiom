#!/usr/bin/env python3
"""Inspect external symbols in the four retained no-Poly SDK archives."""

import argparse
from collections import defaultdict
import hashlib
import importlib.util
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('cvc5_no_poly', ROOT / 'scripts/prepare-cvc5-no-poly.py')
NP = importlib.util.module_from_spec(spec)
spec.loader.exec_module(NP)
C2 = NP.C2
SDK = C2.module('inspect-cvc5-c1-sdk-content')
LINK = C2.module('cvc5_link_formats', 'scripts/cvc5-build-support/link_formats.py')
NM_ARGS = ('--extern-only', '--print-file-name', '--format=posix')


def package_archive(package, pin):
    package_path = C2.regular(C2.local(package['path']))
    with package_path.open('rb') as stream:
        raw = stream.read(package['bytes'] + 1)
    NP.require(len(raw) == package['bytes'] and NP.sha(raw) == package['sha256'],
               'package-identity:' + package['path'])
    payloads = [(name, body) for name, body in SDK.ar_members(raw) if name.startswith('data.tar')]
    NP.require(len(payloads) == 1, 'package-data-member:' + package['path'])
    name, body = payloads[0]
    reader = SDK.ExpandedReader(SDK.expanded_chunks(body, name), {'expanded': 0})
    matches = []
    with tarfile.open(fileobj=reader, mode='r|', bufsize=65536) as data:
        for member in data:
            if SDK.canonical(member.name) != pin['path'][1:]:
                continue
            NP.require(member.isfile() and member.size == pin['bytes'], 'archive-package-member:' + pin['path'])
            matches.append(data.extractfile(member).read())
    NP.require(len(matches) == 1 and len(matches[0]) == pin['bytes']
               and NP.sha(matches[0]) == pin['sha256'], 'archive-identity:' + pin['path'])
    return matches[0]


def nm_output(tool, args, directory):
    result = subprocess.run([str(tool), *args], cwd=directory, env={'LC_ALL': 'C'},
                            capture_output=True, timeout=10, check=False)
    NP.require(result.returncode == 0 and not result.stderr,
               f'llvm-nm exit {result.returncode}: {result.stderr[:4096].decode("ascii", errors="replace")}')
    return result.stdout.decode('ascii')


def symbols(stdout, archive_name, member_names):
    references, definitions = defaultdict(set), defaultdict(set)
    observed = set()
    prefix = f'{archive_name}['
    for line in stdout.splitlines():
        fields = line.split()
        NP.require(len(fields) == 5, 'llvm-nm-field-count:' + line)
        location, symbol, kind, address, size = fields
        member = location[len(prefix):-2]
        NP.require(location.startswith(prefix) and location.endswith(']:') and member in member_names,
                   'llvm-nm-member:' + location)
        NP.require(kind in {'U', 'B', 'D', 'R', 'T', 'W'} and re.fullmatch(r'[0-9a-f]+', address)
                   and re.fullmatch(r'[0-9a-f]+', size), 'llvm-nm-symbol:' + line)
        observed.add(member)
        table = references if kind == 'U' else definitions
        table[symbol].add(member)
    NP.require(observed == member_names, 'llvm-nm-member-coverage:' + archive_name)
    return references, definitions


def review(recipe_sha, tool):
    recipe = NP.checked_recipe(C2.local(NP.RECIPE), recipe_sha)
    inputs_sha = recipe['candidate_inputs']['sha256']
    inputs = NP.read(C2.local(NP.INPUTS), inputs_sha)
    sdk = {}
    for key in ('retention', 'derived_content'):
        ref = inputs['sdk'][key]
        sdk[key] = NP.read(C2.local(ref['path']), ref['sha256'])
    content = {row['requested_path']: row for row in sdk['derived_content']['selected_paths']}
    inventory = {Path(row['path']).name: row for row in sdk['retention']['inventory']}

    with tool.open('rb') as stream:
        tool_sha = hashlib.file_digest(stream, 'sha256').hexdigest()
    archives, tables = {}, {}
    with tempfile.TemporaryDirectory(prefix='cvc5-editline-symbols-') as directory:
        version = nm_output(tool, ('--version',), directory).strip()
        NP.require(bool(version), 'llvm-nm-version-empty')
        for role, pin in inputs['dependency_manifest']['sdk_archives'].items():
            row = content[pin['path'][1:]]
            NP.require(row['status'] == 'resolved' and row['resolved_path'] == row['requested_path']
                       and len(row['files']) == 1, 'archive-sdk-source:' + pin['path'])
            source = row['files'][0]
            package = inventory[f"{source['package']}_{source['version']}_arm64.deb"]
            archive = package_archive(package, pin)
            names = [member['name'] for member in LINK.archive(archive) if member['kind'] == 'object']
            NP.require(len(names) == source['static_archive']['elf_objects'] == len(set(names)),
                       'archive-member-identity:' + pin['path'])
            path = Path(directory) / Path(pin['path']).name
            path.write_bytes(archive)
            stdout = nm_output(tool, (*NM_ARGS, '--', path.name), directory)
            tables[role] = symbols(stdout, path.name, set(names))
            archives[role] = {'archive': pin, 'package': package, 'members': len(names)}

    overlaps = []
    for role, (references, own_definitions) in tables.items():
        external = references.keys() - own_definitions.keys()
        for provider, (_, definitions) in tables.items():
            names = sorted(external & definitions.keys())
            if names:
                overlaps.append({'archive': role, 'provider': provider, 'symbols': [
                    {'name': name, 'references': sorted(references[name]), 'definitions': sorted(definitions[name])}
                    for name in names
                ]})
    return {
        'format': 'radish-cvc5-no-poly-editline-symbol-review', 'version': '0.1',
        'candidate_id': inputs['candidate_id'], 'recipe_sha256': recipe_sha, 'candidate_inputs_sha256': inputs_sha,
        'tool': {'version': version, 'sha256': tool_sha, 'arguments': list(NM_ARGS)},
        'scope': 'strong-undefined-overlap-excluding-own-archive-definitions',
        'archives': archives, 'overlaps': overlaps,
        'build_ready': False, 'execution_ready': False,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--recipe-sha256', required=True)
    parser.add_argument('--nm', type=Path, required=True, help='canonical path to the installed llvm-nm')
    parser.add_argument('--output', type=Path, required=True, help='new absolute path for the local review')
    args = parser.parse_args()
    try:
        result = review(args.recipe_sha256, C2.regular(args.nm))
        C2.write_new(args.output, result)
    except (KeyError, OSError, ValueError, subprocess.TimeoutExpired, tarfile.TarError) as exc:
        parser.exit(1, f'editline symbol review refused: {exc}\n')


if __name__ == '__main__':
    main()

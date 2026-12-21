"""离线审阅用的有限模型读取器。只读取合成材料，不提供生产请求、重放或执行入口。"""
from dataclasses import dataclass
import re

# 仅为本次离线试算赋值。前八项沿用现有 solver 测试夹具，最后四项是探针自定限制。
LIMITS = dict(token_bytes=4194304, tokens=1000000, syntax_nodes=2000000, syntax_depth=128,
              integer_digits=1000, definitions=100000, alias_edges=100000, decode_steps=1000000,
              parameters=32, branches=3200, cases_per_function=100, identifier_bytes=64)
LEX = re.compile(r";[^\r\n]*|[ \t\r\n]+|[()]|[^ \t\r\n();]+")
NUMERAL = re.compile(r"0|[1-9][0-9]*")
LOCAL = re.compile(r"(?:x|i|k)(?:!(?:0|[1-9][0-9]*))?")


@dataclass(frozen=True)
class Signature:
    name: str
    role: str
    origin: str
    result: str
    argument: str = ""


class Reject(ValueError):
    def __init__(self, reason, status=None, offset=0):
        self.reason, self.status, self.offset = reason, status, offset
        super().__init__(reason, status, offset)


class Reader:
    """按 token 读入，UF 的 else 链只保存本函数的已见键，不展开为表达式树。"""

    def __init__(self, catalogue, limits):
        self.status = None
        self.offset = 0
        self.catalogue = {s.name: s for s in catalogue}
        if len(self.catalogue) != len(catalogue):
            raise Reject("duplicate-name")
        for s in catalogue:
            if s.role == "uf":
                legal = ((s.argument == "Int" and s.result in ("Text", "Int", "Bool")) or
                         (s.argument == "Text" and s.result == "Int"))
            else:
                legal = s.role in ("free", "derived") and not s.argument and s.result in ("Text", "Int", "Bool")
            if not legal or not s.origin:
                raise Reject("signature")
        if limits.keys() != LIMITS.keys() or any(type(n) is not int or not 0 <= n < 2**64
                                                  for n in limits.values()):
            raise Reject("limits")
        self.limits = limits
        self.used = dict.fromkeys(limits, 0)

    def fail(self, reason):
        raise Reject(reason, self.status, self.offset)

    def charge(self, key, n=1, peak=False):
        current = self.used[key]
        after = max(current, n) if peak else current + n
        if after > self.limits[key]:
            self.fail(key)
        self.used[key] = after

    def tokens(self, source):
        depth = 0
        # latin-1 是已经通过 UTF-8 校验的 bytes 的一对一视图，保留字节偏移。
        for m in LEX.finditer(source.decode("latin-1")):
            self.offset = m.start()
            if m[0][0] in "; \t\r\n":
                continue
            self.charge("tokens")
            self.charge("syntax_nodes", 2)
            if m[0] == "(":
                depth += 1
                self.charge("syntax_depth", depth, peak=True)
            if m[0] == ")":
                depth -= 1
                if depth < 0:
                    self.fail("unmatched-close")
            yield m[0]
        self.offset = len(source)
        if depth:
            self.fail("unclosed")

    def take(self, want=None):
        t = next(self.stream, None)
        if t is None or (want is not None and want != t):
            self.fail("syntax")
        return t

    def identifier(self, name):
        self.charge("identifier_bytes", len(name), peak=True)
        self.charge("decode_steps")
        return name

    def digits(self, n, positive=False):
        self.charge("integer_digits", len(n), peak=True)
        if not NUMERAL.fullmatch(n) or (positive and n == "0"):
            self.fail("numeral")
        return n

    def constant(self, first, sort, head=None):
        if first == "(":
            head = self.take() if head is None else head
            if head == "-" and sort == "Int":
                value = "(- " + self.digits(self.take(), True) + ")"
            elif head == "as" and sort == "Text":
                value = self.take()
                if not value.startswith("@Text_"):
                    self.fail("constant")
                self.digits(value[6:])
                self.take("Text")
            else:
                self.fail("constant")
            self.take(")")
            return value
        if sort == "Bool" and first in ("true", "false"):
            return first
        if sort == "Text" and first.startswith("@Text_"):
            self.digits(first[6:])
            return first
        if sort == "Int" and first[0] in "0123456789":
            return self.digits(first)
        self.fail("constant")

    def function(self, spec):
        self.charge("parameters")
        self.take("(")
        param = self.identifier(self.take())
        if not LOCAL.fullmatch(param) or param in self.catalogue:
            self.fail("local-name")
        self.take(spec.argument)
        self.take(")")
        self.take(")")
        self.take(spec.result)
        seen = set()
        while True:
            first = self.take()
            head = self.take() if first == "(" else None
            if head != "ite":
                self.constant(first, spec.result, head)
                break
            self.charge("branches")
            self.charge("cases_per_function", len(seen) + 1, peak=True)
            self.take("(")
            self.take("=")
            if self.identifier(self.take()) != param:
                self.fail("scope")
            key = self.constant(self.take(), spec.argument)
            self.charge("decode_steps")
            if key in seen:
                self.fail("duplicate-key")
            seen.add(key)
            self.take(")")
            self.constant(self.take(), spec.result)
        for _ in seen:
            self.take(")")

    def model(self):
        seen, values, aliases = set(), {}, {}
        while (start := self.take()) != ")":
            if start != "(":
                self.fail("syntax")
            self.charge("definitions")
            self.take("define-fun")
            name = self.identifier(self.take())
            if name not in self.catalogue:
                self.fail("unknown-name")
            if name in seen:
                self.fail("duplicate-definition")
            seen.add(name)
            spec = self.catalogue[name]
            self.take("(")
            if spec.argument:
                self.function(spec)
            else:
                self.take(")")
                self.take(spec.result)
                token = self.take()
                ref = self.catalogue.get(token)
                if ref is None:
                    values[name] = self.constant(token, spec.result)
                elif ref.argument or ref.result != spec.result:
                    self.fail("alias-sort")
                else:
                    self.charge("alias_edges")
                    aliases[name] = self.identifier(token)
            self.take(")")
        return seen, values, aliases

    def read(self, source):
        self.charge("token_bytes", len(source))
        self.stream = self.tokens(source)
        status = self.take()
        if status not in ("sat", "unsat", "unknown"):
            self.fail("status")
        self.status = status
        if status == "unsat":
            if next(self.stream, None) is not None:
                self.fail("trailing")
            return None
        token = next(self.stream, None)
        if token is None and status == "unknown":
            return None
        if token != "(":
            self.fail("syntax")
        seen, values, aliases = self.model()
        if next(self.stream, None) is not None:
            self.fail("trailing")
        if status == "sat":
            for s in self.catalogue.values():
                self.charge("decode_steps")
                if s.role != "derived" and s.name not in seen:
                    self.fail("missing-" + s.role)
        for name in aliases:
            path = set()
            at = name
            while at not in values:
                self.charge("decode_steps")
                if at in path:
                    self.fail("alias-cycle")
                if at not in aliases:
                    self.fail("alias-missing")
                path.add(at)
                at = aliases[at]
            for item in path:
                self.charge("decode_steps")
                values[item] = values[at]
        if status == "sat":
            return {s.name: values[s.name] for s in self.catalogue.values() if s.role == "free"}
        return None


def inspect_frame(expected, supplied, stdout, limits, *, bound=True, stderr=b"", complete=True,
                  exited_ok=True, terminated=False):
    """本地比较重建清单及合成传输条件，不签发请求身份或候选制品。"""
    if expected != supplied or not bound:
        raise Reject("binding")
    if not complete or not exited_ok or terminated or len(stdout) > 4194304 or len(stderr) > 65536:
        raise Reject("transport")
    for buf in (stdout, stderr):
        try:
            buf.decode()
        except UnicodeDecodeError as error:
            raise Reject("utf8", offset=error.start) from error
        if re.search(rb"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]", buf):
            raise Reject("control")
    reader = Reader(expected, limits)
    free = reader.read(stdout)
    return reader.status, free, reader.used

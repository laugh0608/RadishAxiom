//! 路径只来自本地重建结果。检查时不执行旧目录中的内容，也不跟随报告中的链接。
use super::*;
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub(super) fn directory(name: &str) -> io::Result<PathBuf> {
    if name.is_empty()
        || name.len() > 64
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a short ASCII name",
        ));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let tmp = root.join(".tmp");
    require_directory(&tmp)?;
    Ok(tmp.join(format!("stock-review-{name}")))
}

pub(super) fn require_directory(path: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(io::Error::other(format!(
            "expected a real directory: {}",
            path.display()
        )));
    }
    Ok(())
}

impl Review {
    pub(super) fn export(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir(dir)?;
        // 所有原件和逐项说明成功写入后才写入口。部分输出保留供排查，不覆盖或自动重试。
        for (name, bytes) in &self.files {
            if name != INDEX {
                File::create_new(dir.join(name))?.write_all(bytes)?;
            }
        }
        File::create_new(dir.join(INDEX))?.write_all(&self.files[INDEX])?;
        self.check(dir)
    }

    pub(super) fn check(&self, dir: &Path) -> io::Result<()> {
        require_directory(dir)?;
        let mut missing: std::collections::BTreeSet<_> =
            self.files.keys().map(String::as_str).collect();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let key = entry.file_name();
            let Some(name) = key.to_str().filter(|name| missing.remove(*name)) else {
                return Err(io::Error::other(format!("unexpected file {key:?}")));
            };
            let expected = &self.files[name];
            if !entry.file_type()?.is_file() {
                return Err(io::Error::other(format!("expected regular file {key:?}")));
            }
            // 不按外部声明长度分配。只读取本地预期长度外加一个字节来识别追加。
            let mut actual = Vec::new();
            File::open(entry.path())?
                .take(expected.len() as u64 + 1)
                .read_to_end(&mut actual)?;
            if actual != *expected {
                return Err(io::Error::other(format!("bytes differ for {key:?}")));
            }
        }
        if let Some(name) = missing.first() {
            return Err(io::Error::other(format!(
                "incomplete review, missing {name:?}"
            )));
        }
        Ok(())
    }
}

#[test]
fn readback_requires_the_exact_files_and_cannot_overwrite_an_export() -> io::Result<()> {
    for invalid in ["", "..", "/tmp", "dir/name", "a.b"] {
        assert!(directory(invalid).is_err());
    }
    let root = crate::replay::tests::temp("review");
    let dir = root.join("cases");
    let review = stock_review();
    review.export(&dir)?;
    assert_eq!(
        review.export(&dir).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    let expected = stock_review();
    expected.check(&dir)?;
    // 保留原件，只换页内的观察链接。再保留索引，换掉其指向的正文。
    let index = std::str::from_utf8(&review.files[INDEX]).unwrap();
    let observations: Vec<_> = tests::links(index)
        .filter(|s| s.ends_with(".jcs"))
        .collect();
    let (a, b) = (observations[0], observations[1]);
    let rejects = |name: &str| {
        let error = expected.check(&dir).unwrap_err();
        assert!(error.to_string().contains(name), "{error}");
    };
    fs::write(dir.join(INDEX), index.replace(a, b))?;
    rejects(INDEX);
    fs::write(dir.join(INDEX), index)?;
    fs::write(dir.join(a), &review.files[b])?;
    rejects(a);
    fs::write(dir.join(a), &review.files[a])?;
    File::create_new(dir.join("extra"))?;
    rejects("extra");
    fs::remove_file(dir.join("extra"))?;
    fs::remove_file(dir.join(INDEX))?;
    rejects(INDEX);
    #[cfg(unix)]
    {
        let copy = root.join(INDEX);
        fs::write(&copy, &review.files[INDEX])?;
        std::os::unix::fs::symlink(&copy, dir.join(INDEX))?;
        rejects("expected regular file");
        fs::remove_file(dir.join(INDEX))?;
        fs::remove_file(copy)?;
    }
    for name in review.files.keys().filter(|s| *s != INDEX) {
        fs::remove_file(dir.join(name))?;
    }
    fs::remove_dir(dir)?;
    fs::remove_dir(root)
}

#[test]
#[ignore = "explicit local export or read-only comparison of synthetic stock cases"]
fn offline_stock_review() -> io::Result<()> {
    let command = std::env::var("RADISHAXIOM_STOCK_REVIEW").expect("set export:NAME or check:NAME");
    let (action, name) = command
        .split_once(':')
        .expect("expected export:NAME or check:NAME");
    let dir = directory(name)?;
    let review = stock_review();
    tests::check_links(&review);
    match action {
        "export" => review.export(&dir)?,
        "check" => review.check(&dir)?,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected export or check",
            ));
        }
    }
    eprintln!(
        "{} files matched · {}",
        review.files.len(),
        dir.join(INDEX).display()
    );
    Ok(())
}

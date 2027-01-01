use std::collections::BTreeSet;

fn quoted_after<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let rest = line.split(marker).nth(1)?;
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn rust_network_names() -> Vec<String> {
    let source = include_str!("../src/stdlib.rs");
    let start = source
        .find("fn network_entries()")
        .expect("network_entries registry");
    let block = &source[start..];
    let end = block
        .find("\n}\n")
        .or_else(|| block.find("\r\n}\r\n"))
        .expect("network_entries end");
    block[..end]
        .lines()
        .filter_map(|line| {
            let name = quoted_after(line.trim_start(), "(\"")?;
            let native = quoted_after(line, "native(\"")?;
            assert_eq!(name, native);
            Some(name.to_string())
        })
        .collect()
}

fn c_network_names() -> Vec<String> {
    let source = include_str!("../src/crt/niva_net.c");
    source
        .lines()
        .filter_map(|line| {
            let name = quoted_after(line, "nv_dict_set_raw(d, \"")?;
            let native = quoted_after(line, "nv_native_new(\"")?;
            assert_eq!(name, native);
            Some(name.to_string())
        })
        .collect()
}

#[test]
fn t1074() {
    let rust = rust_network_names();
    let c = c_network_names();
    let rust_set: BTreeSet<&str> = rust.iter().map(String::as_str).collect();
    let c_set: BTreeSet<&str> = c.iter().map(String::as_str).collect();
    assert_eq!(rust.len(), rust_set.len());
    assert_eq!(c.len(), c_set.len());
    assert_eq!(rust_set, c_set);
    for removed in ["اجلب_sftp", "نزل_sftp", "اطلب_http3"] {
        assert!(!rust_set.contains(removed));
        assert!(!c_set.contains(removed));
    }
}

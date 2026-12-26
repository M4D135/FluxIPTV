use super::*;
fn hash(b: &[u8]) -> String {
    hex(ring::digest::digest(&SHA256, b).as_ref())
}
#[test]
fn update_package_version_and_one_line_proof() {
    for s in ["1", "12.3", "0.9.42", "0.2.1"] {
        assert!(announced(s, 3))
    }
    for s in [
        "",
        "0.9.42/..",
        "../0.9.42",
        "0.9.42?x",
        "0.9.42#x",
        "0.9.42@evil.invalid",
        "0.9.42/",
        "0..9",
        "0.9.42.1",
        "v0.9.42",
        "0.9.x",
        " 0.9.42",
        "0.9.42 ",
        "0.9.42\n",
        "1234567890",
        "%2e%2e",
    ] {
        assert!(!announced(s, 84))
    }
    for build in [0, -1, 1 << 31, i64::MAX] {
        assert!(!announced("0.9.42", build))
    }
    let name = "FLUX-Android.apk";
    let h = hash(b"the bytes of a package");
    assert_eq!(proof(&format!("{h}  {name}\n"), name), Some(h.clone()));
    assert_eq!(
        proof(&format!("{} *{name}\r\n", h.to_uppercase()), name),
        Some(h.clone())
    );
    for s in [
        String::new(),
        h.clone(),
        format!("{h}  x.zip"),
        format!("{h} {name}"),
        format!("{}  {name}", &h[1..]),
        format!("{h}  {name}\n{h}  {name}\n"),
        "<html>404</html>".into(),
        format!("zz{}  {name}", &h[2..]),
        format!("{h}  {name}\n{}", " ".repeat(512)),
    ] {
        assert_eq!(proof(&s, name), None)
    }
}
#[test]
fn update_package_partial_or_complete_or_altered() {
    let bytes = &b"the bytes of a package"[..];
    let h = hash(bytes);
    for n in [0, 9, bytes.len()] {
        let mut copied = vec![];
        let mut total = 0;
        assert!(copy(&bytes[..n], &bytes[n..], &mut copied, &h, |n| total = n).unwrap());
        assert_eq!(total, bytes.len() as u64);
        assert_eq!(&copied, &bytes[n..]);
    }
    let mut wrong = bytes.to_vec();
    wrong[2] ^= 1;
    assert!(!copy(&wrong[..9], &bytes[9..], io::sink(), &h, |_| {}).unwrap());
    assert!(!copy(io::empty(), &wrong[..], io::sink(), &h, |_| {}).unwrap());
    assert!(!copy(io::empty(), io::empty(), io::sink(), &hash(&[]), |_| {}).unwrap());
    struct Cut;
    impl Read for Cut {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("cut"))
        }
    }
    assert!(copy(io::empty(), Cut, io::sink(), &h, |_| {}).is_err());
    let mut reached = 0;
    assert!(!copy(io::repeat(0), bytes, io::sink(), &h, |n| reached = n).unwrap());
    assert!(reached <= MAX_PACKAGE);
    assert!(!copy(io::empty(), io::repeat(0), io::sink(), &h, |n| reached = n).unwrap());
    assert!(reached <= MAX_PACKAGE);
}
#[test]
fn update_failure_installer_and_download() {
    use Failure::*;
    for (n, result) in [
        (6, Storage),
        (5, Conflict),
        (7, Incompatible),
        (2, Blocked),
        (3, Aborted),
        (4, Invalid),
        (8, Unknown),
    ] {
        assert_eq!(installer(n, ""), result)
    }
    for (msg, result) in [
        ("INSTALL_FAILED_INSUFFICIENT_STORAGE", Storage),
        ("not enough space", Storage),
        ("INSTALL_FAILED_UPDATE_INCOMPATIBLE", Conflict),
        ("INSTALL_FAILED_VERSION_DOWNGRADE", Conflict),
        ("INSTALL_FAILED_NO_MATCHING_ABIS", Incompatible),
        ("INSTALL_FAILED_USER_RESTRICTED", Blocked),
        ("INSTALL_PARSE_FAILED_NOT_APK", Invalid),
        ("something new", Unknown),
        ("", Unknown),
    ] {
        assert_eq!(installer(1, msg), result)
    }
    for s in ["unknown host", "timeout", "unexpected end of stream", ""] {
        assert_eq!(interruption(&io::Error::other(s), false), Network)
    }
    for completed in [false, true] {
        assert_eq!(
            interruption(&io::Error::other("ENOSPC"), completed),
            Storage
        )
    }
    assert_eq!(
        interruption(&io::Error::other("session closed"), true),
        Unknown
    );
    assert_eq!(room(77 * 1024 * 1024), 186 * 1024 * 1024);
    assert_eq!(room(0), 0);
    assert_eq!(
        detail("  INSTALL_FAILED\n\tUPDATE   INCOMPATIBLE \0 "),
        "INSTALL_FAILED UPDATE INCOMPATIBLE"
    );
    assert_eq!(detail("HTTP 404"), "HTTP 404");
    assert!(detail(&"mot ".repeat(60)).len() <= 160);
}
#[test]
fn only_the_same_test_signer_and_a_newer_build() {
    let make = |build, signer: &str| Package {
        build,
        signer: signer.into(),
        version: "0.2.1".into(),
    };
    assert_eq!(
        compatible(&make(2, "A"), &make(3, "B")),
        Err(Failure::Conflict)
    );
    assert_eq!(
        compatible(&make(2, "A"), &make(2, "A")),
        Err(Failure::Conflict)
    );
    assert_eq!(
        compatible(&make(3, "A"), &make(2, "A")),
        Err(Failure::Conflict)
    );
    assert!(compatible(&make(2, "A"), &make(3, "A")).is_ok());
}

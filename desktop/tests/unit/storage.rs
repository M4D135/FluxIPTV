use super::*;
#[test]
fn encrypted_catalogue_is_account_bound_and_corruption_is_detected() {
    let c = Catalog {
        items: vec![
            Item {
                title: "Film fictif".into(),
                url: "https://media.invalid/demo".into(),
                ..Default::default()
            };
            4001
        ],
        ..Default::default()
    };
    let key = [42; 32];
    let mut bytes = seal(&c, "a", &key).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("media.invalid"));
    assert_eq!(open(bytes.clone(), "a", &key).unwrap().items.len(), 4001);
    assert!(open(bytes.clone(), "b", &key).is_err());
    bytes[10] ^= 1;
    assert!(open(bytes, "a", &key).is_err());
    assert!(location("../elsewhere").is_err())
}

use super::auth::*;

#[test]
fn correct_password_verifies() {
    assert!(password_supported());
    let c = new_challenge().expect("challenge");
    let mac = compute_mac("secret", &c, 0x1234, 1);
    assert!(verify_mac("secret", &c, 0x1234, 1, &mac));
}

#[test]
fn wrong_inputs_fail() {
    let c = new_challenge().expect("challenge");
    let mac = compute_mac("secret", &c, 0x1234, 1);
    assert!(!verify_mac("Secret", &c, 0x1234, 1, &mac));
    assert!(!verify_mac("secret", &c, 0x1235, 1, &mac));
    assert!(!verify_mac("secret", &c, 0x1234, 2, &mac));
    let other = new_challenge().expect("challenge");
    assert!(!verify_mac("secret", &other, 0x1234, 1, &mac));
}

#[test]
fn challenges_are_unique() {
    let a = new_challenge().expect("a");
    let b = new_challenge().expect("b");
    assert_ne!(a.nonce, b.nonce);
    assert_ne!(a.salt, b.salt);
    assert_ne!(a.nonce, a.salt);
}

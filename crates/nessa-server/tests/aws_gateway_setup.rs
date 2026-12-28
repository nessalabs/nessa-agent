use std::process::Command;

#[test]
fn spec_awsdep_024_the_release_prints_its_own_setup_and_needs_no_settings_for_it() {
    let printed = Command::new(env!("CARGO_BIN_EXE_nessa"))
        .args(["deployment", "aws-gateway-setup"])
        .env_clear()
        .output()
        .unwrap();
    assert!(printed.status.success());
    assert!(
        printed.stdout == include_bytes!("../../../deploy/aws/cdk/lib/boot/gateway-setup.sh"),
        "the setup script is printed whole and alone"
    );
}

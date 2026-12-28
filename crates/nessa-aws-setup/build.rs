use std::{env, fs, path::PathBuf};

fn main() {
    let path = "../../protocol/defaults/company-sign-in.json";
    println!("cargo:rerun-if-changed={path}");
    let spelled: serde_json::Value =
        serde_json::from_slice(&fs::read(path).expect("company sign-in spelling readable"))
            .expect("company sign-in spelling is JSON");
    let mut code = String::new();
    for (name, constant) in [
        ("issuer", "ISSUER"),
        ("clientId", "CLIENT_ID"),
        ("enterpriseName", "ENTERPRISE_NAME"),
    ] {
        let pattern = spelled[name]["pattern"].as_str().expect("a pattern");
        let longest = spelled[name]["maxLength"].as_u64().expect("a length");
        code.push_str(&format!(
            "const {constant}: Spelling = Spelling {{ pattern: {pattern:?}, longest: {longest} }};\n"
        ));
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR")).join("company_sign_in.rs"),
        code,
    )
    .expect("write company sign-in spelling");
}

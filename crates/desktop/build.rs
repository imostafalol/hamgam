fn main() {
    println!("cargo:rerun-if-changed=res/hamgam.rc");
    println!("cargo:rerun-if-changed=res/hamgam.ico");
    println!("cargo:rerun-if-changed=res/hamgam.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("res/hamgam.rc", embed_resource::NONE).manifest_required().unwrap();
    }
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(axon_store)");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some()
        && std::env::var_os("CARGO_FEATURE_MICROSOFT_STORE").is_some()
    {
        println!("cargo:rustc-cfg=axon_store");
    }
    println!("cargo:rerun-if-changed=axon.rc");
    println!("cargo:rerun-if-changed=assets/axon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for("axon.rc", ["axon"], embed_resource::NONE)
            .manifest_required()
            .expect("could not embed the AXON executable icon");
    }
}

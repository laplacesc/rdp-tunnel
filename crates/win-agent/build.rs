fn main() {
    // Static MSVC CRT: the agent runs on hosts where vcruntime140.dll can be missing or
    // access-denied (seen on Windows Server 2016), failing with 0xc0000022 before main().
    // Only the final link needs it, so this stays local to the agent binary.
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.ends_with("-windows-msvc") {
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:msvcrt.lib");
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:vcruntime.lib");
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:ucrt.lib");
        println!("cargo:rustc-link-arg-bins=libcmt.lib");
        println!("cargo:rustc-link-arg-bins=libvcruntime.lib");
        println!("cargo:rustc-link-arg-bins=libucrt.lib");
    }
}

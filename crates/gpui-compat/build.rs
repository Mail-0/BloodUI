use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-env-changed=BLOOD");
    println!("cargo:rerun-if-env-changed=BLOOD_CC");
    println!("cargo:rerun-if-env-changed=HOME");
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.join("../..");
    let entries = [root.clone(), root.join("c_abi")]
        .into_iter()
        .flat_map(|dir| fs::read_dir(dir).expect("read BloodUI package directory"));
    for entry in entries {
        let path = entry.unwrap().path();
        if path.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            name == "package.lock"
                || (name.ends_with(".blood")
                    && !name.ends_with("_tests.blood")
                    && name != "benches.blood")
        }) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let library_name = match target_os.as_str() {
        "linux" => "libbloodui_compat.so",
        "macos" => "libbloodui_compat.dylib",
        _ => panic!("the BloodUI GPUI crate supports Linux and macOS"),
    };
    assert_eq!(
        env::var("HOST").unwrap(),
        env::var("TARGET").unwrap(),
        "the BloodUI library must be built on the target platform"
    );

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let home = env::var_os("HOME").map(PathBuf::from);
    let blood = env::var_os("BLOOD")
        .map(PathBuf::from)
        .or_else(|| {
            home.as_ref()
                .map(|home| home.join(".blood/bin/blood"))
                .filter(|path| path.is_file())
        })
        .unwrap_or_else(|| PathBuf::from("blood"));
    let mut command = Command::new(blood);
    if target_os == "linux" && env::var_os("BLOOD_CC").is_none() {
        if let Some(cc) = home
            .map(|home| home.join(".local/blood-cc/bin/clang"))
            .filter(|path| path.is_file())
        {
            command.env("BLOOD_CC", cc);
        }
    }
    let output = command
        .current_dir(root)
        .args(["build", "bloodui.c_abi", "--emit", "cdylib", "--emit-header"])
        .arg(out.join("bloodui_compat.h"))
        .arg("-o")
        .arg(out.join(library_name))
        .output()
        .expect("launch blood; set BLOOD to the path to the Blood compiler");
    assert!(
        output.status.success(),
        "BloodUI shared library build failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=dylib=bloodui_compat");
}

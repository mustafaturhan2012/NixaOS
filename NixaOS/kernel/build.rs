use std::env;
use std::path::PathBuf;
use std::process::Command;

fn find_tool(candidates: &[&str]) -> String {
    for &c in candidates {
        if Command::new(c).arg("--version").output().is_ok() {
            return c.to_string();
        }
    }
    candidates[0].to_string()
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Linker script relative to manifest_dir so it works from any cwd.
    let linker_script = manifest_dir.join("linker.ld");
    println!("cargo:rustc-link-arg=-T{}", linker_script.display());
    println!("cargo:rerun-if-changed={}", linker_script.display());

    // Compile freestanding C graphics & math modules using LLVM clang.
    let clang = find_tool(&[
        "/opt/homebrew/opt/llvm/bin/clang",
        "clang",
    ]);
    let ar = find_tool(&[
        "/opt/homebrew/opt/llvm/bin/llvm-ar",
        "llvm-ar",
        "ar",
    ]);

    let c_dir = manifest_dir.join("c");
    let c_files = ["nixa_blur.c", "nixa_math.c"];
    println!("cargo:rerun-if-changed={}", c_dir.join("nixa_gfx.h").display());

    let mut objs = Vec::new();
    for file in &c_files {
        let src = c_dir.join(file);
        let obj = out_dir.join(format!("{}.o", file));
        println!("cargo:rerun-if-changed={}", src.display());

        let status = Command::new(&clang)
            .args([
                "--target=aarch64-unknown-none-elf",
                "-ffreestanding",
                "-fno-builtin",
                "-fno-stack-protector",
                "-fno-exceptions",
                "-nostdlib",
                "-O3",
                "-fstrict-aliasing",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-I",
            ])
            .arg(&c_dir)
            .arg("-c")
            .arg(&src)
            .arg("-o")
            .arg(&obj)
            .status()
            .expect("failed to invoke clang to compile C kernel modules");

        if !status.success() {
            panic!("clang failed compiling {}", src.display());
        }
        objs.push(obj);
    }

    let lib_path = out_dir.join("libnixa_c.a");
    let _ = std::fs::remove_file(&lib_path);
    let mut cmd = Command::new(&ar);
    cmd.arg("rcs").arg(&lib_path);
    for o in &objs {
        cmd.arg(o);
    }
    let status = cmd.status().expect("failed to invoke llvm-ar");
    if !status.success() {
        panic!("llvm-ar failed building libnixa_c.a");
    }

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=nixa_c");
}

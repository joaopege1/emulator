//! Compila o rcheevos (a biblioteca oficial do RetroAchievements, em C, licença
//! MIT) junto com o rustnes. O código fica em vendor/rcheevos (versão 12.5.0).
//!
//! Só o que um NES precisa: o rc_client, a avaliação das conquistas (rcheevos),
//! as chamadas à API (rapi) e o hash de ROMs de cartucho (rhash). CDs, ZIP e
//! ROMs criptografadas ficam de fora pelos defines RC_HASH_NO_*.

fn main() {
    let raiz = "vendor/rcheevos/src";
    let mut arquivos = vec![
        format!("{raiz}/rc_client.c"),
        format!("{raiz}/rc_compat.c"),
        format!("{raiz}/rc_util.c"),
        format!("{raiz}/rc_version.c"),
        format!("{raiz}/rhash/hash.c"),
        format!("{raiz}/rhash/hash_rom.c"),
        format!("{raiz}/rhash/md5.c"),
    ];
    for pasta in ["rapi", "rcheevos"] {
        for e in std::fs::read_dir(format!("{raiz}/{pasta}")).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "c") {
                arquivos.push(p.to_string_lossy().into_owned());
            }
        }
    }
    arquivos.sort();

    cc::Build::new()
        .files(&arquivos)
        .include("vendor/rcheevos/include")
        .define("RC_STATIC", None)
        .define("RC_CLIENT_SUPPORTS_HASH", None)
        .define("RC_HASH_NO_DISC", None)
        .define("RC_HASH_NO_ZIP", None)
        .define("RC_HASH_NO_ENCRYPTED", None)
        .warnings(false)
        .compile("rcheevos");

    println!("cargo:rerun-if-changed=vendor/rcheevos");
    println!("cargo:rerun-if-changed=build.rs");
}

//! The draft guard's refusals, one rule at a time.

use super::{check_imports, check_path, check_shaders, check_tsconfig, manifest};
use crate::drafts::RelPath;

fn path(text: &str) -> RelPath {
    RelPath::parse(text).unwrap()
}

#[test]
fn the_manifest_keeps_only_allowed_keys_and_its_own_id() {
    let text = manifest(
        r#"{"id":"dev.other","name":"P","build":2,"theme":"theme.json","capabilities":{"host":["subspace.system.metrics"]}}"#,
        "draft.p",
    )
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["id"], "draft.p");
    assert_eq!(value["capabilities"]["host"][0], "subspace.system.metrics");
    for native in [
        r#"{"rust":["crate"]}"#,
        r#"{"root":"crate"}"#,
        r#"{"dependencies":{"acme-ui":"1"}}"#,
        r#"{"capabilities":{"network":true}}"#,
        r#"{"entry":"build.rs"}"#,
        r#"{"theme":"../theme.json"}"#,
    ] {
        assert!(manifest(native, "draft.p").is_err(), "{native}");
    }
}

#[test]
fn native_and_package_files_are_refused_ignoring_case() {
    for name in [
        "build.rs",
        "src/lib.rs",
        "Cargo.toml",
        "CARGO.lock",
        "nsh.lock",
        "mise.toml",
        "mise.local.toml",
        "mise/config.toml",
        "package.json",
        "node_modules/x.js",
        "rust-toolchain.toml",
    ] {
        assert!(check_path(&path(name)).is_err(), "{name}");
    }
    assert!(check_path(&path("src/App.tsx")).is_ok());
}

#[test]
fn imports_name_nsh_or_files_inside_the_draft() {
    let file = path("tests/app.test.tsx");
    let ok = "import { mount } from \"nsh\";\nimport { expect } from 'nsh/test';\nimport type { M } from \"../src/model\";\nimport \"./setup\";\nconst a = Array.from([1]);\nimport.meta;";
    assert!(check_imports(&file, ok).is_ok());
    let prose = "// import s from \"/etc/hosts\"\n/* require(\"fs\") */\nconst t = <Text>Readings from the host</Text>;\nx.import(y);";
    assert!(check_imports(&file, prose).is_ok());
    for bad in [
        "import s from \"/Users/me/outside/s.json\";",
        "import s from \"../../outside/s.json\";",
        "import s from \"file:///etc/hosts\";",
        "import s from \"react\";",
        "export * from \"https://example.invalid/x.js\";",
        "const m = await import(name);",
        "const m = require(\"fs\");",
        "const m = await import /* hidden */ (\"/Users/me/outside/s.json\");",
        "const m = await import(/* a name */ name);",
        "const m = require /* c */ (`fs`);",
        "const m = require(name);",
        "export { a } from `./x`;",
        "import s from \"./.hidden\";",
    ] {
        assert!(check_imports(&file, bad).is_err(), "{bad}");
    }
}

#[test]
fn a_tsconfig_cannot_map_imports_elsewhere() {
    assert!(check_tsconfig(r#"{"compilerOptions":{"jsx":"preserve"}}"#).is_ok());
    assert!(
        check_tsconfig(r#"{"extends":"./.nsh/tsconfig.json","include":["src/**/*.ts"]}"#).is_ok()
    );
    assert!(check_tsconfig(r#"{"include":["../../**/*.ts"]}"#).is_err());
    assert!(check_tsconfig(r#"{"compilerOptions":{"paths":{"x":["/etc"]}}}"#).is_err());
    assert!(check_tsconfig(r#"{"extends":"../base.json"}"#).is_err());
}

#[test]
fn a_draft_shader_has_no_loop() {
    let file = path("App.tsx");
    let ok = "const s = `fn shade(uv: vec2f) -> vec4f { return vec4f(uv, 0.0, 1.0); }`;\nfor (const x of xs) {}";
    assert!(check_shaders(&file, ok).is_ok());
    let commented = "const s = `// no loop, no for, no while\nfn shade(uv: vec2f) -> vec4f { return vec4f(uv, 0.0, 1.0); }`;";
    assert!(check_shaders(&file, commented).is_ok());
    for body in [
        "loop { }  return vec4f(0.0);",
        "for (var i = 0; i < 9; i++) { } return vec4f(0.0);",
        "var i = 0; while (i < 9) { i++; } return vec4f(0.0);",
        "if (uv.x > 0.5) { loop { } } return vec4f(0.0);",
    ] {
        let source = format!("const s = `fn shade(uv: vec2f) -> vec4f {{ {body} }}`;");
        let refused = check_shaders(&file, &source).err().unwrap_or_default();
        assert!(refused.contains("cannot loop"), "{body}: {refused}");
    }
    let built = "const s = `fn shade(uv: vec2f) -> vec4f { ${body} }`;";
    assert!(check_shaders(&file, built).is_err());
}

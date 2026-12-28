//! The shaders are WGSL a browser takes. The desktop's compiler is more lenient than Chrome's,
//! where one that does not parse ends the whole page.

use std::path::Path;

/// The first expression of `source` that has `^`, `&` or `|` beside another operator with no
/// parentheses between them, which the language forbids: the line it ends on.
fn mixed_bits(source: &str) -> Option<usize> {
    const BITS: [&str; 3] = ["^", "&", "|"];
    // The operators seen in the expression at each depth of brackets.
    let mut depths: Vec<Vec<&str>> = vec![Vec::new()];
    for (n, line) in source.lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        let (mut at, mut after_value) = (0, false);
        while let Some(c) = code[at..].chars().next() {
            let two = code.get(at..at + 2).unwrap_or_default();
            let len = match two {
                "<<" | ">>" | "&&" | "||" | "==" | "!=" | "<=" | ">=" | "->" => 2,
                _ => c.len_utf8(),
            };
            let token = &code[at..at + len];
            at += len;
            let seen = depths.last_mut()?;
            match token {
                "(" | "[" | "{" => depths.push(Vec::new()),
                ")" | "]" | "}" => {
                    depths.pop();
                    if token == "}" {
                        depths.last_mut()?.clear();
                    }
                }
                ";" | "," | "=" | "&&" | "||" | "==" | "!=" => seen.clear(),
                "*" | "+" | "-" | "/" | "%" | "<<" | ">>" | "^" | "&" | "|" if after_value => {
                    let mixed = seen
                        .iter()
                        .any(|s| *s != token && (BITS.contains(s) || BITS.contains(&token)));
                    if mixed {
                        return Some(n + 1);
                    }
                    seen.push(token);
                }
                _ => {}
            }
            if c != ' ' {
                after_value = c.is_alphanumeric() || matches!(c, '_' | ')' | ']');
            }
        }
    }
    None
}

fn check(dir: &Path, found: &mut Vec<String>, count: &mut usize) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            check(&path, found, count);
        } else if path.extension().is_some_and(|e| e == "wgsl") {
            *count += 1;
            if let Some(line) = mixed_bits(&std::fs::read_to_string(&path).unwrap()) {
                found.push(format!("{}:{line}", path.display()));
            }
        }
    }
}

#[test]
fn a_shader_puts_parentheses_round_what_a_bit_operator_joins() {
    assert_eq!(mixed_bits("let a = 1u;\nvar h = x * 3u ^ y * 5u;"), Some(2));
    assert_eq!(mixed_bits("var h = (x * 3u) ^ (y * 5u) ^ z;"), None);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (mut found, mut count) = (Vec::new(), 0);
    check(&root.join("src"), &mut found, &mut count);
    check(&root.join("../gfx/src"), &mut found, &mut count);
    assert!(count > 20, "the shaders were found: {count}");
    assert!(found.is_empty(), "add parentheses: {found:#?}");
}

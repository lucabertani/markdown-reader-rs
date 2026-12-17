/// Lightweight native LaTeX-to-Unicode converter for inline and display math (F12).
/// No web engine required.
pub fn latex_to_unicode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    let chars: Vec<char> = input.trim().chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    break;
                }
                if !chars[i].is_ascii_alphabetic() {
                    match chars[i] {
                        '\\' => out.push('\n'),
                        ',' | ';' | ':' | ' ' => out.push(' '),
                        '!' => {}
                        c => out.push(c),
                    }
                    i += 1;
                    continue;
                }
                let start = i;
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let cmd: String = chars[start..i].iter().collect();
                match cmd.as_str() {
                    "frac" | "dfrac" | "tfrac" => {
                        let num = read_group(&chars, &mut i);
                        let den = read_group(&chars, &mut i);
                        out.push('(');
                        out.push_str(&latex_to_unicode(&num));
                        out.push_str(") / (");
                        out.push_str(&latex_to_unicode(&den));
                        out.push(')');
                    }
                    "sqrt" => {
                        let body = read_group(&chars, &mut i);
                        out.push('√');
                        out.push('(');
                        out.push_str(&latex_to_unicode(&body));
                        out.push(')');
                    }
                    "text" | "mathrm" | "mathbf" | "mathit" | "operatorname" | "mathcal" => {
                        let body = read_group(&chars, &mut i);
                        out.push_str(&body);
                    }
                    "left" | "right" | "big" | "Big" | "displaystyle" => {}
                    "quad" => out.push_str("  "),
                    "qquad" => out.push_str("    "),
                    "hat" => {
                        let body = read_group(&chars, &mut i);
                        out.push_str(&latex_to_unicode(&body));
                        out.push('\u{0302}');
                    }
                    "bar" | "overline" => {
                        let body = read_group(&chars, &mut i);
                        out.push_str(&latex_to_unicode(&body));
                        out.push('\u{0304}');
                    }
                    "vec" => {
                        let body = read_group(&chars, &mut i);
                        out.push_str(&latex_to_unicode(&body));
                        out.push('\u{20D7}');
                    }
                    other => {
                        if let Some(sym) = symbol_for(other) {
                            out.push_str(sym);
                        } else {
                            out.push_str(other);
                        }
                    }
                }
            }
            '^' => {
                i += 1;
                let group = read_group(&chars, &mut i);
                let rendered = latex_to_unicode(&group);
                if let Some(sup) = to_superscript(&rendered) {
                    out.push_str(&sup);
                } else {
                    out.push('^');
                    out.push_str(&rendered);
                }
            }
            '_' => {
                i += 1;
                let group = read_group(&chars, &mut i);
                let rendered = latex_to_unicode(&group);
                if let Some(sub) = to_subscript(&rendered) {
                    out.push_str(&sub);
                } else {
                    out.push('_');
                    out.push_str(&rendered);
                }
            }
            '{' | '}' => {
                i += 1;
            }
            '~' => {
                out.push(' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }

    out
}

fn read_group(chars: &[char], i: &mut usize) -> String {
    while *i < chars.len() && chars[*i].is_whitespace() {
        *i += 1;
    }
    if *i >= chars.len() {
        return String::new();
    }
    if chars[*i] == '{' {
        *i += 1;
        let mut depth = 1usize;
        let mut s = String::new();
        while *i < chars.len() && depth > 0 {
            let c = chars[*i];
            *i += 1;
            if c == '{' {
                depth += 1;
                s.push(c);
            } else if c == '}' {
                depth -= 1;
                if depth > 0 {
                    s.push(c);
                }
            } else {
                s.push(c);
            }
        }
        s
    } else {
        let c = chars[*i];
        *i += 1;
        c.to_string()
    }
}

fn to_superscript(s: &str) -> Option<String> {
    let mut out = String::new();
    for c in s.chars() {
        let mapped = match c {
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            '+' => '⁺',
            '-' => '⁻',
            '=' => '⁼',
            '(' => '⁽',
            ')' => '⁾',
            'n' => 'ⁿ',
            'i' => 'ⁱ',
            'x' => 'ˣ',
            'y' => 'ʸ',
            ' ' => ' ',
            _ => return None,
        };
        out.push(mapped);
    }
    Some(out)
}

fn to_subscript(s: &str) -> Option<String> {
    let mut out = String::new();
    for c in s.chars() {
        let mapped = match c {
            '0' => '₀',
            '1' => '₁',
            '2' => '₂',
            '3' => '₃',
            '4' => '₄',
            '5' => '₅',
            '6' => '₆',
            '7' => '₇',
            '8' => '₈',
            '9' => '₉',
            '+' => '₊',
            '-' => '₋',
            '=' => '₌',
            '(' => '₍',
            ')' => '₎',
            'i' => 'ᵢ',
            'j' => 'ⱼ',
            'k' => 'ₖ',
            'n' => 'ₙ',
            'x' => 'ₓ',
            ' ' => ' ',
            _ => return None,
        };
        out.push(mapped);
    }
    Some(out)
}

fn symbol_for(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        // Greek lowercase
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" | "vartheta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" | "varpi" => "π",
        "rho" | "varrho" => "ρ",
        "sigma" | "varsigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" | "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        // Greek uppercase
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        // Operators & relations
        "pm" => "±",
        "mp" => "∓",
        "times" => "×",
        "div" => "÷",
        "cdot" => "·",
        "ast" => "∗",
        "star" => "⋆",
        "circ" => "∘",
        "leq" | "le" => "≤",
        "geq" | "ge" => "≥",
        "neq" | "ne" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "simeq" => "≃",
        "propto" => "∝",
        "ll" => "≪",
        "gg" => "≫",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "iint" => "∬",
        "oint" => "∮",
        "forall" => "∀",
        "exists" => "∃",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "supset" => "⊃",
        "subseteq" => "⊆",
        "supseteq" => "⊇",
        "cup" => "∪",
        "cap" => "∩",
        "emptyset" | "varnothing" => "∅",
        "land" | "wedge" => "∧",
        "lor" | "vee" => "∨",
        "neg" | "lnot" => "¬",
        "to" | "rightarrow" => "→",
        "leftarrow" | "gets" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" | "implies" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" | "iff" => "⇔",
        "mapsto" => "↦",
        "uparrow" => "↑",
        "downarrow" => "↓",
        "dots" | "ldots" => "…",
        "cdots" => "⋯",
        "therefore" => "∴",
        "because" => "∵",
        "degree" => "°",
        "prime" => "′",
        "langle" => "⟨",
        "rangle" => "⟩",
        "lfloor" => "⌊",
        "rfloor" => "⌋",
        "lceil" => "⌈",
        "rceil" => "⌉",
        "sin" => "sin",
        "cos" => "cos",
        "tan" => "tan",
        "log" => "log",
        "ln" => "ln",
        "exp" => "exp",
        "lim" => "lim",
        "min" => "min",
        "max" => "max",
        "sup" => "sup",
        "inf" => "inf",
        _ => return None,
    })
}

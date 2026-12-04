//! Twig's conditional and null-coalescing operators, rewritten for MiniJinja (ADR 0006, F14):
//!
//! | Twig | MiniJinja |
//! | --- | --- |
//! | `c ? a : b` | `(a if c else b)` |
//! | `c ? a` | `(a if c else "")` |
//! | `a ?: b` | `(a if a else b)` |
//! | `a..b` | `range(a, (b) + 1)` |
//! | `x.y ?? b` | `(x.y if x is defined and x is not none and x.y is defined and x.y is not none else b)` |
//!
//! Precedence follows Twig: `? :` and `?:` are the loosest operators and associate to the right;
//! `??` binds tighter than every binary operator, so its operands are single postfix chains
//! (`a.b[c]|f(x)`). Each prefix of the left operand is tested so that an undefined parent never
//! raises an error, which matches Twig with `strict_variables` off.
//! Source: Twig 3 documentation, "Twig for Template Designers", operators section.

use super::expr::{Kind, tokens};

#[derive(Debug, Clone)]
enum Node {
    Tok(Kind, String),
    Group(String, Vec<Node>, String),
    /// Already rewritten text, treated as one primary expression.
    Done(String),
}

impl Node {
    fn is(&self, text: &str) -> bool {
        matches!(self, Node::Tok(Kind::Punct, t) if t == text)
    }

    fn is_space(&self) -> bool {
        matches!(self, Node::Tok(Kind::Space, _))
    }

    /// A primary expression: a name, literal, bracketed group or rewritten operand.
    fn is_primary(&self) -> bool {
        matches!(
            self,
            Node::Tok(Kind::Name | Kind::Number | Kind::String, _)
                | Node::Group(..)
                | Node::Done(_)
        )
    }
}

/// Rewrites every `? :`, `?:` and `??` in a (MiniJinja-ready) expression. Errors on unbalanced
/// brackets or an operator with a missing operand.
pub fn rewrite(source: &str) -> Result<String, String> {
    let nodes = parse(source)?;
    let rendered = render_items(&nodes, false)?;
    // Operands may be repeated and whitespace around them is dropped: turn line breaks between
    // tokens into spaces, then put the source's line breaks back at the end, so the translated
    // template keeps the line count that error locations rely on (F03 source map).
    let mut out = String::with_capacity(rendered.len());
    for tok in tokens(&rendered) {
        let text = &rendered[tok.range.clone()];
        if tok.kind == Kind::Space {
            out.push_str(&text.replace('\n', " "));
        } else {
            out.push_str(text);
        }
    }
    let (have, want) = (out.matches('\n').count(), source.matches('\n').count());
    if have > want {
        return Err("a repeated operand spans several lines".to_owned());
    }
    out.extend(std::iter::repeat_n('\n', want - have));
    Ok(out)
}

fn parse(source: &str) -> Result<Vec<Node>, String> {
    let mut stack: Vec<(String, Vec<Node>)> = vec![(String::new(), Vec::new())];
    for tok in tokens(source) {
        let text = source[tok.range.clone()].to_owned();
        match (tok.kind, text.as_str()) {
            (Kind::Punct, "(" | "[" | "{") => stack.push((text, Vec::new())),
            (Kind::Punct, ")" | "]" | "}") => {
                let (open, children) = stack.pop().ok_or("unbalanced brackets")?;
                let matches = matches!(
                    (open.as_str(), text.as_str()),
                    ("(", ")") | ("[", "]") | ("{", "}")
                );
                let parent = stack
                    .last_mut()
                    .filter(|_| matches)
                    .ok_or("unbalanced brackets")?;
                parent.1.push(Node::Group(open, children, text));
            }
            _ => stack
                .last_mut()
                .ok_or("unbalanced brackets")?
                .1
                .push(Node::Tok(tok.kind, text)),
        }
    }
    match stack.pop() {
        Some((open, nodes)) if open.is_empty() && stack.is_empty() => Ok(nodes),
        _ => Err("unbalanced brackets".to_owned()),
    }
}

fn text(nodes: &[Node]) -> Result<String, String> {
    let mut out = String::new();
    for node in nodes {
        match node {
            Node::Tok(_, t) | Node::Done(t) => out.push_str(t),
            Node::Group(open, children, close) => {
                out.push_str(open);
                out.push_str(&render_items(children, open == "{")?);
                out.push_str(close);
            }
        }
    }
    Ok(out)
}

/// Splits a sequence at top-level commas and rewrites each item; in a hash the key before the
/// first `:` is kept as it is.
fn render_items(nodes: &[Node], hash: bool) -> Result<String, String> {
    let mut out = String::new();
    for (i, item) in nodes.split(|n| n.is(",")).enumerate() {
        if i > 0 {
            out.push(',');
        }
        let key_end = hash
            .then(|| {
                item.iter()
                    .take_while(|n| !n.is("?") && !n.is("?:"))
                    .position(|n| n.is(":"))
            })
            .flatten();
        match key_end {
            Some(colon) => {
                out.push_str(&text(&item[..=colon])?);
                out.push_str(&conditional(&item[colon + 1..])?);
            }
            None => out.push_str(&conditional(item)?),
        }
    }
    Ok(out)
}

/// Leading and trailing whitespace of a slice, so rewrites keep the author's spacing outside.
fn split_space(nodes: &[Node]) -> (&[Node], &[Node], &[Node]) {
    let start = nodes
        .iter()
        .position(|n| !n.is_space())
        .unwrap_or(nodes.len());
    let end = nodes
        .iter()
        .rposition(|n| !n.is_space())
        .map_or(start, |i| i + 1);
    (&nodes[..start], &nodes[start..end], &nodes[end..])
}

fn conditional(nodes: &[Node]) -> Result<String, String> {
    let Some(q) = nodes.iter().position(|n| n.is("?") || n.is("?:")) else {
        return coalesce(nodes);
    };
    let (before, condition, _) = split_space(&nodes[..q]);
    let (_, _, after) = split_space(nodes);
    if condition.is_empty() {
        return Err("`?` without a condition".to_owned());
    }
    let condition = coalesce(condition)?;
    let lead = text(before)?;
    let trail = text(after)?;
    let body = &nodes[q + 1..nodes.len() - after.len()];
    let rewritten = if nodes[q].is("?:") {
        let other = trimmed(body)?;
        format!("({condition} if {condition} else {other})")
    } else {
        let mut depth = 0usize;
        let colon = body.iter().position(|n| {
            if n.is("?") {
                depth += 1;
            } else if n.is(":") {
                if depth == 0 {
                    return true;
                }
                depth -= 1;
            }
            false
        });
        let (then, other) = match colon {
            Some(c) => (trimmed(&body[..c])?, trimmed(&body[c + 1..])?),
            None => (trimmed(body)?, "\"\"".to_owned()),
        };
        format!("({then} if {condition} else {other})")
    };
    Ok(format!("{lead}{rewritten}{trail}"))
}

fn trimmed(nodes: &[Node]) -> Result<String, String> {
    let (_, middle, _) = split_space(nodes);
    if middle.is_empty() {
        return Err("operator without an operand".to_owned());
    }
    Ok(conditional(middle)?.trim().to_owned())
}

/// Index of the first node of the postfix chain that ends at `end` (inclusive).
fn chain_start(nodes: &[Node], end: usize) -> Option<usize> {
    if !nodes[end].is_primary() {
        return None;
    }
    let mut start = end;
    loop {
        let Some(prev) = start.checked_sub(1) else {
            return Some(start);
        };
        // `a.b`, `a|f`: an operator joins the element before it.
        if nodes[prev].is(".") || nodes[prev].is("|") {
            match prev.checked_sub(1) {
                Some(p) if nodes[p].is_primary() => start = p,
                _ => return None,
            }
            continue;
        }
        // `f(x)`, `a[0]`: a call or subscript directly after a primary.
        if matches!(&nodes[start], Node::Group(open, ..) if open != "{") && nodes[prev].is_primary()
        {
            start = prev;
            continue;
        }
        return Some(start);
    }
}

/// Index of the last node of the postfix chain that starts at `start`.
fn chain_end(nodes: &[Node], start: usize) -> Option<usize> {
    if !nodes.get(start)?.is_primary() {
        return None;
    }
    let mut end = start;
    loop {
        match nodes.get(end + 1) {
            Some(n) if n.is(".") || n.is("|") => match nodes.get(end + 2) {
                Some(next) if next.is_primary() => end += 2,
                _ => return None,
            },
            Some(Node::Group(open, ..)) if open != "{" => end += 1,
            _ => return Some(end),
        }
    }
}

/// `x is defined and x is not none` for every prefix of the chain that ends before a `.` or a
/// subscript, up to the first call or filter, then for the whole chain.
fn guards(chain: &[Node]) -> Result<String, String> {
    let mut tests = Vec::new();
    for i in 1..chain.len() {
        let stops = chain[i].is(".") || matches!(&chain[i], Node::Group(open, ..) if open == "[");
        if chain[i].is("|") || matches!(&chain[i], Node::Group(open, ..) if open == "(") {
            break;
        }
        if stops {
            tests.push(text(&chain[..i])?);
        }
    }
    tests.push(text(chain)?);
    Ok(tests
        .iter()
        .map(|t| format!("{t} is defined and {t} is not none"))
        .collect::<Vec<_>>()
        .join(" and "))
}

fn coalesce(nodes: &[Node]) -> Result<String, String> {
    let mut nodes = nodes.to_vec();
    while let Some(op) = nodes.iter().position(|n| n.is("??") || n.is("..")) {
        let range = nodes[op].is("..");
        let left_end = (0..op).rev().find(|&i| !nodes[i].is_space());
        let right_start = (op + 1..nodes.len()).find(|&i| !nodes[i].is_space());
        let (Some(left_end), Some(right_start)) = (left_end, right_start) else {
            return Err("`??` without an operand".to_owned());
        };
        let left_start = chain_start(&nodes, left_end).ok_or("`??` without a left operand")?;
        let right_end = chain_end(&nodes, right_start).ok_or("`??` without a right operand")?;
        let left = &nodes[left_start..=left_end];
        if range {
            // Twig ranges include their end; operands are single postfix chains here.
            let replacement = format!(
                "range({}, ({}) + 1)",
                text(left)?,
                text(&nodes[right_start..=right_end])?
            );
            nodes.splice(left_start..=right_end, [Node::Done(replacement)]);
            continue;
        }
        let replacement = format!(
            "({} if {} else {})",
            text(left)?,
            guards(left)?,
            text(&nodes[right_start..=right_end])?
        );
        nodes.splice(left_start..=right_end, [Node::Done(replacement)]);
    }
    text(&nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(source: &str) -> String {
        rewrite(source).unwrap_or_else(|e| panic!("{source}: {e}"))
    }

    #[test]
    fn conditional_forms() {
        assert_eq!(ok("a ? 'x' : 'y'"), "('x' if a else 'y')");
        assert_eq!(ok(" a ? b "), " (b if a else \"\") ");
        assert_eq!(ok("a ?: 'none'"), "(a if a else 'none')");
        assert_eq!(
            ok("a ? b : c ? d : e"),
            "(b if a else (d if c else e))",
            "right associative"
        );
        assert_eq!(ok("a ? (b ? 1 : 2) : 3"), "(((1 if b else 2)) if a else 3)");
        assert_eq!(
            ok("x == 1 and y ? 'a'|upper : z"),
            "('a'|upper if x == 1 and y else z)"
        );
    }

    #[test]
    fn inside_arguments_and_hashes() {
        assert_eq!(ok("f(a ? 1 : 2, b)"), "f((1 if a else 2), b)");
        assert_eq!(
            ok("{\"class\": on ? 'active' : '', \"n\": 1}"),
            "{\"class\": ('active' if on else ''), \"n\": 1}"
        );
        assert_eq!(ok("items[0:2]"), "items[0:2]", "slices are left alone");
    }

    #[test]
    fn null_coalescing() {
        assert_eq!(
            ok("a ?? 'x'"),
            "(a if a is defined and a is not none else 'x')"
        );
        assert_eq!(
            ok("post.title ?? 'Untitled'"),
            "(post.title if post is defined and post is not none and post.title is defined and post.title is not none else 'Untitled')"
        );
        assert_eq!(
            ok("a ?? b ?? c"),
            "((a if a is defined and a is not none else b) if (a if a is defined and a is not none else b) is defined and (a if a is defined and a is not none else b) is not none else c)"
        );
        assert_eq!(
            ok("x ~ a ?? b"),
            "x ~ (a if a is defined and a is not none else b)",
            "`??` binds tighter than `~`"
        );
        assert_eq!(
            ok("c ? a ?? 1 : 2"),
            "((a if a is defined and a is not none else 1) if c else 2)"
        );
    }

    #[test]
    fn line_breaks_are_kept() {
        let out = ok("a\n ?\n b\n : c");
        assert_eq!(out.matches('\n').count(), 3);
        assert!(out.starts_with("(b if a else c)"));
    }

    #[test]
    fn ranges() {
        assert_eq!(ok("1..3"), "range(1, (3) + 1)");
        assert_eq!(ok("1..n|length"), "range(1, (n|length) + 1)");
    }

    #[test]
    fn errors() {
        assert!(rewrite("? a : b").is_err());
        assert!(rewrite("a ?? ").is_err());
        assert!(rewrite("(a ? b : c").is_err());
    }
}

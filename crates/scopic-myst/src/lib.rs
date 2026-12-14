//! `scopic-myst` — `MyST` subset parser & directive pipeline (§6).

pub mod ast;
pub mod colon_fence;
pub mod parser;

pub use ast::{Align, Block, DirectiveBody, DirectiveNode, Inline, Node, PortAst, Span};
pub use parser::parse_port;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frontmatter_headings_and_scopic_directives() {
        let md = r"---
    id: index
    title: Solver Overview
    summary: Top-level entry point.
    ---

    # Welcome to **ScOpic**

    This `Port` links to the solver core.

    ```{portal} solver
    :summary: Numerical integration loop
    ```

    ```{anchor} src/solver.rs#step
    :caption: Time stepper
    ```
    ";
        // Strip the 4-space indentation used in the raw string literal
        let dedented: String = md
            .lines()
            .map(|l| l.strip_prefix("    ").unwrap_or(l))
            .collect::<Vec<_>>()
            .join("\n");

        let ast = parse_port(dedented.as_bytes(), "index.md");
        assert!(
            ast.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            ast.diagnostics
        );

        let (fm, _) = ast.frontmatter.expect("frontmatter must be parsed");
        assert_eq!(fm.id.as_deref(), Some("index"));
        assert_eq!(fm.title.as_deref(), Some("Solver Overview"));

        assert_eq!(ast.blocks.len(), 4);
        assert!(matches!(
            ast.blocks[0].value,
            Block::Heading { level: 1, .. }
        ));
        assert!(matches!(ast.blocks[1].value, Block::Paragraph(_)));

        match &ast.blocks[2].value {
            Block::Directive(d) => {
                assert_eq!(d.name, "portal");
                assert_eq!(d.argument.as_deref(), Some("solver"));
                assert_eq!(d.options.len(), 1);
                assert_eq!(d.options[0].0, "summary");
            }
            other => panic!("expected portal directive, got {other:?}"),
        }

        match &ast.blocks[3].value {
            Block::Directive(d) => {
                assert_eq!(d.name, "anchor");
                assert_eq!(d.argument.as_deref(), Some("src/solver.rs#step"));
            }
            other => panic!("expected anchor directive, got {other:?}"),
        }
    }

    #[test]
    fn parses_colon_fences_math_labels_roles_and_tables() {
        let md = "\
% MyST line comment stripped
(eq-navier)=
$$
\\partial_t u + u \\cdot \\nabla u = -\\nabla p
$$

See {eq}`eq-navier` and {port}`turbulence` for details.

:::{note}
:title: Important Assumption
Incompressible flow with **unit** density.
:::

| Term | Meaning |
| :--- | ---: |
| $u$ | Velocity |
";
        let ast = parse_port(md.as_bytes(), "theory.md");
        assert!(
            ast.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            ast.diagnostics
        );
        assert_eq!(ast.blocks.len(), 4);

        match &ast.blocks[0].value {
            Block::Math { tex, label } => {
                assert_eq!(label.as_deref(), Some("eq-navier"));
                assert!(tex.contains("\\partial_t u"));
            }
            other => panic!("expected Math block, got {other:?}"),
        }

        match &ast.blocks[1].value {
            Block::Paragraph(inlines) => {
                assert!(inlines.iter().any(|n| matches!(
                    &n.value,
                    Inline::Role { name, content } if name == "eq" && content == "eq-navier"
                )));
                assert!(inlines.iter().any(|n| matches!(
                    &n.value,
                    Inline::Role { name, content } if name == "port" && content == "turbulence"
                )));
            }
            other => panic!("expected Paragraph with roles, got {other:?}"),
        }

        match &ast.blocks[2].value {
            Block::Directive(d) => {
                assert_eq!(d.name, "note");
                assert!(matches!(d.body, DirectiveBody::Parsed(_)));
            }
            other => panic!("expected note directive, got {other:?}"),
        }

        assert!(matches!(ast.blocks[3].value, Block::Table { .. }));
    }

    #[test]
    fn tight_list_items_keep_their_text() {
        let ast = parse_port(b"- one *two*\n- three\n  - nested\n", "l.md");
        let Block::List { items, .. } = &ast.blocks[0].value else {
            panic!("expected a list: {:?}", ast.blocks);
        };
        let Block::Paragraph(first) = &items[0][0].value else {
            panic!("tight item lost its text: {:?}", items[0]);
        };
        assert!(matches!(&first[0].value, Inline::Text(t) if t == "one "));
        assert!(matches!(&first[1].value, Inline::Emph(_)));
        assert!(matches!(&items[1][0].value, Block::Paragraph(_)));
        assert!(
            matches!(&items[1][1].value, Block::List { .. }),
            "nested list follows the text"
        );
    }

    #[test]
    fn undefined_footnote_reference_is_kept_as_a_reference() {
        let ast = parse_port(b"note[^missing] and [^ no].\n", "f.md");
        let Block::Paragraph(i) = &ast.blocks[0].value else {
            panic!("paragraph");
        };
        let refs: Vec<&str> = i
            .iter()
            .filter_map(|n| match &n.value {
                Inline::FootnoteRef(l) => Some(l.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(refs, vec!["missing"], "labels with spaces stay text: {i:?}");
        let r = i
            .iter()
            .find(|n| matches!(n.value, Inline::FootnoteRef(_)))
            .expect("footnote ref");
        assert_eq!((r.span.line, r.span.col), (1, 5));
    }
}

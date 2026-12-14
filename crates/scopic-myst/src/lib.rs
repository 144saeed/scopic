//! `scopic-myst` — `MyST` subset parser & directive pipeline (§6).

pub mod ast;
pub mod parser;

pub use ast::{Block, DirectiveBody, DirectiveNode, Inline, Node, PortAst, Span};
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
}

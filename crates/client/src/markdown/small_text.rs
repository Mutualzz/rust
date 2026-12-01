use markdown_it::parser::block::{BlockRule, BlockState};
use markdown_it::parser::inline::InlineRoot;
use markdown_it::plugins::cmark::block::list::ListScanner;
use markdown_it::{MarkdownIt, Node, NodeValue};

#[derive(Debug)]
pub struct SmallText;
impl NodeValue for SmallText {}

pub fn small_text_prefix(line: &str) -> Option<usize> {
    let rest = line.strip_prefix("-#")?;
    let content = rest.trim_start_matches([' ', '\t']);
    let starts_with_text = content
        .chars()
        .next()
        .is_some_and(|character| !character.is_whitespace());
    (content.len() < rest.len() && starts_with_text).then(|| line.len() - content.len())
}

pub struct SmallTextScanner;

impl BlockRule for SmallTextScanner {
    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        if state.line_indent(state.line) >= state.md.max_indent {
            return None;
        }
        let line = state.get_line(state.line);
        let prefix = small_text_prefix(line)?;
        let content = line[prefix..].trim_end().to_owned();
        let first_nonspace = state.line_offsets[state.line].first_nonspace;
        let mut node = Node::new(SmallText);
        node.children.push(Node::new(InlineRoot::new(
            content,
            vec![(0, first_nonspace + prefix)],
        )));
        Some((node, 1))
    }
}

pub fn add(parser: &mut MarkdownIt) {
    parser
        .block
        .add_rule::<SmallTextScanner>()
        .before::<ListScanner>();
}

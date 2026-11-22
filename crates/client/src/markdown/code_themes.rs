use super::highlight::{CodeThemeData, CodeThemeRule};

pub const GITHUB_DARK: CodeThemeData = CodeThemeData {
    name: "github-dark",
    foreground: "#e1e4e8",
    rules: &[
        CodeThemeRule {
            scopes: &[
                "comment",
                "punctuation.definition.comment",
                "string.comment",
            ],
            foreground: "#6a737d",
        },
        CodeThemeRule {
            scopes: &[
                "constant",
                "entity.name.constant",
                "variable.other.constant",
                "variable.other.enummember",
                "variable.language",
            ],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["entity", "entity.name"],
            foreground: "#b392f0",
        },
        CodeThemeRule {
            scopes: &["variable.parameter.function"],
            foreground: "#e1e4e8",
        },
        CodeThemeRule {
            scopes: &["entity.name.tag"],
            foreground: "#85e89d",
        },
        CodeThemeRule {
            scopes: &["keyword"],
            foreground: "#f97583",
        },
        CodeThemeRule {
            scopes: &["storage", "storage.type"],
            foreground: "#f97583",
        },
        CodeThemeRule {
            scopes: &[
                "storage.modifier.package",
                "storage.modifier.import",
                "storage.type.java",
            ],
            foreground: "#e1e4e8",
        },
        CodeThemeRule {
            scopes: &[
                "string",
                "punctuation.definition.string",
                "string punctuation.section.embedded source",
            ],
            foreground: "#9ecbff",
        },
        CodeThemeRule {
            scopes: &["support"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["meta.property-name"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["variable"],
            foreground: "#ffab70",
        },
        CodeThemeRule {
            scopes: &["variable.other"],
            foreground: "#e1e4e8",
        },
        CodeThemeRule {
            scopes: &["invalid.broken"],
            foreground: "#fdaeb7",
        },
        CodeThemeRule {
            scopes: &["invalid.deprecated"],
            foreground: "#fdaeb7",
        },
        CodeThemeRule {
            scopes: &["invalid.illegal"],
            foreground: "#fdaeb7",
        },
        CodeThemeRule {
            scopes: &["invalid.unimplemented"],
            foreground: "#fdaeb7",
        },
        CodeThemeRule {
            scopes: &["carriage-return"],
            foreground: "#24292e",
        },
        CodeThemeRule {
            scopes: &["message.error"],
            foreground: "#fdaeb7",
        },
        CodeThemeRule {
            scopes: &["string variable"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["source.regexp", "string.regexp"],
            foreground: "#dbedff",
        },
        CodeThemeRule {
            scopes: &[
                "string.regexp.character-class",
                "string.regexp constant.character.escape",
                "string.regexp source.ruby.embedded",
                "string.regexp string.regexp.arbitrary-repitition",
            ],
            foreground: "#dbedff",
        },
        CodeThemeRule {
            scopes: &["string.regexp constant.character.escape"],
            foreground: "#85e89d",
        },
        CodeThemeRule {
            scopes: &["support.constant"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["support.variable"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["meta.module-reference"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["punctuation.definition.list.begin.markdown"],
            foreground: "#ffab70",
        },
        CodeThemeRule {
            scopes: &["markup.heading", "markup.heading entity.name"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["markup.quote"],
            foreground: "#85e89d",
        },
        CodeThemeRule {
            scopes: &["markup.italic"],
            foreground: "#e1e4e8",
        },
        CodeThemeRule {
            scopes: &["markup.bold"],
            foreground: "#e1e4e8",
        },
        CodeThemeRule {
            scopes: &["markup.inline.raw"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &[
                "markup.deleted",
                "meta.diff.header.from-file",
                "punctuation.definition.deleted",
            ],
            foreground: "#fdaeb7",
        },
        CodeThemeRule {
            scopes: &[
                "markup.inserted",
                "meta.diff.header.to-file",
                "punctuation.definition.inserted",
            ],
            foreground: "#85e89d",
        },
        CodeThemeRule {
            scopes: &["markup.changed", "punctuation.definition.changed"],
            foreground: "#ffab70",
        },
        CodeThemeRule {
            scopes: &["markup.ignored", "markup.untracked"],
            foreground: "#2f363d",
        },
        CodeThemeRule {
            scopes: &["meta.diff.range"],
            foreground: "#b392f0",
        },
        CodeThemeRule {
            scopes: &["meta.diff.header"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["meta.separator"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &["meta.output"],
            foreground: "#79b8ff",
        },
        CodeThemeRule {
            scopes: &[
                "brackethighlighter.tag",
                "brackethighlighter.curly",
                "brackethighlighter.round",
                "brackethighlighter.square",
                "brackethighlighter.angle",
                "brackethighlighter.quote",
            ],
            foreground: "#d1d5da",
        },
        CodeThemeRule {
            scopes: &["brackethighlighter.unmatched"],
            foreground: "#fdaeb7",
        },
        CodeThemeRule {
            scopes: &["constant.other.reference.link", "string.other.link"],
            foreground: "#dbedff",
        },
    ],
};

pub const GITHUB_LIGHT: CodeThemeData = CodeThemeData {
    name: "github-light",
    foreground: "#24292e",
    rules: &[
        CodeThemeRule {
            scopes: &[
                "comment",
                "punctuation.definition.comment",
                "string.comment",
            ],
            foreground: "#6a737d",
        },
        CodeThemeRule {
            scopes: &[
                "constant",
                "entity.name.constant",
                "variable.other.constant",
                "variable.other.enummember",
                "variable.language",
            ],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["entity", "entity.name"],
            foreground: "#6f42c1",
        },
        CodeThemeRule {
            scopes: &["variable.parameter.function"],
            foreground: "#24292e",
        },
        CodeThemeRule {
            scopes: &["entity.name.tag"],
            foreground: "#22863a",
        },
        CodeThemeRule {
            scopes: &["keyword"],
            foreground: "#d73a49",
        },
        CodeThemeRule {
            scopes: &["storage", "storage.type"],
            foreground: "#d73a49",
        },
        CodeThemeRule {
            scopes: &[
                "storage.modifier.package",
                "storage.modifier.import",
                "storage.type.java",
            ],
            foreground: "#24292e",
        },
        CodeThemeRule {
            scopes: &[
                "string",
                "punctuation.definition.string",
                "string punctuation.section.embedded source",
            ],
            foreground: "#032f62",
        },
        CodeThemeRule {
            scopes: &["support"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["meta.property-name"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["variable"],
            foreground: "#e36209",
        },
        CodeThemeRule {
            scopes: &["variable.other"],
            foreground: "#24292e",
        },
        CodeThemeRule {
            scopes: &["invalid.broken"],
            foreground: "#b31d28",
        },
        CodeThemeRule {
            scopes: &["invalid.deprecated"],
            foreground: "#b31d28",
        },
        CodeThemeRule {
            scopes: &["invalid.illegal"],
            foreground: "#b31d28",
        },
        CodeThemeRule {
            scopes: &["invalid.unimplemented"],
            foreground: "#b31d28",
        },
        CodeThemeRule {
            scopes: &["carriage-return"],
            foreground: "#fafbfc",
        },
        CodeThemeRule {
            scopes: &["message.error"],
            foreground: "#b31d28",
        },
        CodeThemeRule {
            scopes: &["string variable"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["source.regexp", "string.regexp"],
            foreground: "#032f62",
        },
        CodeThemeRule {
            scopes: &[
                "string.regexp.character-class",
                "string.regexp constant.character.escape",
                "string.regexp source.ruby.embedded",
                "string.regexp string.regexp.arbitrary-repitition",
            ],
            foreground: "#032f62",
        },
        CodeThemeRule {
            scopes: &["string.regexp constant.character.escape"],
            foreground: "#22863a",
        },
        CodeThemeRule {
            scopes: &["support.constant"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["support.variable"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["meta.module-reference"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["punctuation.definition.list.begin.markdown"],
            foreground: "#e36209",
        },
        CodeThemeRule {
            scopes: &["markup.heading", "markup.heading entity.name"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["markup.quote"],
            foreground: "#22863a",
        },
        CodeThemeRule {
            scopes: &["markup.italic"],
            foreground: "#24292e",
        },
        CodeThemeRule {
            scopes: &["markup.bold"],
            foreground: "#24292e",
        },
        CodeThemeRule {
            scopes: &["markup.inline.raw"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &[
                "markup.deleted",
                "meta.diff.header.from-file",
                "punctuation.definition.deleted",
            ],
            foreground: "#b31d28",
        },
        CodeThemeRule {
            scopes: &[
                "markup.inserted",
                "meta.diff.header.to-file",
                "punctuation.definition.inserted",
            ],
            foreground: "#22863a",
        },
        CodeThemeRule {
            scopes: &["markup.changed", "punctuation.definition.changed"],
            foreground: "#e36209",
        },
        CodeThemeRule {
            scopes: &["markup.ignored", "markup.untracked"],
            foreground: "#f6f8fa",
        },
        CodeThemeRule {
            scopes: &["meta.diff.range"],
            foreground: "#6f42c1",
        },
        CodeThemeRule {
            scopes: &["meta.diff.header"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["meta.separator"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &["meta.output"],
            foreground: "#005cc5",
        },
        CodeThemeRule {
            scopes: &[
                "brackethighlighter.tag",
                "brackethighlighter.curly",
                "brackethighlighter.round",
                "brackethighlighter.square",
                "brackethighlighter.angle",
                "brackethighlighter.quote",
            ],
            foreground: "#586069",
        },
        CodeThemeRule {
            scopes: &["brackethighlighter.unmatched"],
            foreground: "#b31d28",
        },
        CodeThemeRule {
            scopes: &["constant.other.reference.link", "string.other.link"],
            foreground: "#032f62",
        },
    ],
};

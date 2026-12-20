; A clause's text, a ghost item, a ghost field and a `prove!` are AnTT.
((antt_text) @injection.content
 (#set! injection.language "antt"))

; Doc comments are Markdown.
((line_comment) @injection.content
 (#match? @injection.content "^//[/!]")
 (#offset! @injection.content 0 3 0 0)
 (#set! injection.language "markdown_inline"))

((line_comment) @injection.content
 (#not-match? @injection.content "^//[/!]")
 (#set! injection.language "comment"))

((block_comment) @injection.content
 (#set! injection.language "comment"))

// Apply Nook — template "classic-1".
// ATS-friendly: one column, A4, contact in the body, plain bullets, no tables,
// columns, icons or text boxes. All person data comes from /data.json and is
// only ever inserted as text (never evaluated as markup).

#let data = json("/data.json")
#let is-pt = data.lang == "pt-BR"
#let accent = rgb("#1f3a5f")
#let muted = rgb("#4a4a4a")

#set document(title: data.name, author: data.name)
#set page(paper: "a4", margin: (x: 18mm, top: 16mm, bottom: 16mm))
#set text(
  font: "Inter",
  size: 10.5pt,
  lang: if is-pt { "pt" } else { "en" },
  region: if is-pt { "BR" } else { "US" },
  hyphenate: false,
  ligatures: false,
  discretionary-ligatures: false,
  historical-ligatures: false,
  // Line boxes from ascender to descender: with the leading below, every
  // baseline step is > 1.5em, which is what pdf-extract needs to emit a
  // newline between lines (see README.md).
  top-edge: "ascender",
  bottom-edge: "descender",
)
#set par(justify: false, leading: 0.36em, spacing: 0.5em)
#set list(marker: [•], indent: 0.2em, body-indent: 0.5em, spacing: 0.36em)

#let present(value) = value != none and value != ""

#let section-heading(title) = block(above: 1.1em, below: 0.5em, sticky: true)[
  #text(size: 11.5pt, weight: "bold", fill: accent)[#title]
  #v(-0.62em)
  #line(length: 100%, stroke: 0.6pt + accent)
]

// The entry header (title · period, subtitle) is sticky: it never stays alone
// at the bottom of a page, apart from its first line of content.
#let entry-block(entry) = block(above: 0.7em, below: 0.3em)[
  #block(sticky: true, above: 0em, below: 0.5em)[
    #if present(entry.title) {
      text(weight: "semibold")[#entry.title]
      if present(entry.period) [ · #entry.period]
    } else if present(entry.period) {
      text[#entry.period]
    }
    #if present(entry.subtitle) {
      if present(entry.title) or present(entry.period) { linebreak() }
      text(fill: muted)[#entry.subtitle]
    }
  ]
  #if present(entry.text) { par[#entry.text] }
  // Consecutive list items share one list; a line written without "- " is a paragraph.
  #{
    let plain = entry.at("unmarked", default: ())
    let items = ()
    for (i, line) in entry.bullets.enumerate() {
      if i in plain {
        if items.len() > 0 { list(..items); items = () }
        par[#line]
      } else {
        items.push([#line])
      }
    }
    if items.len() > 0 { list(..items) }
  }
  #if entry.tags.len() > 0 { par[#entry.tags.join(" · ")] }
]

// Header: name, headline and contact, all in the body.
#text(size: 19pt, weight: "bold")[#data.name]
#if present(data.headline) {
  linebreak()
  text(size: 11.5pt, fill: muted)[#data.headline]
}
#if data.contact.len() > 0 {
  linebreak()
  // Each item is a box so links never break at "/" (keeps them intact in the text layer).
  text(size: 9.5pt, data.contact.map(c => box[#c]).join[ · ])
}

#for section in data.sections {
  if section.entries.len() > 0 {
    section-heading(section.title)
    for entry in section.entries { entry-block(entry) }
  }
}

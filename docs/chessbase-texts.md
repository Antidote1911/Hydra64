# Texts of a ChessBase database (.cbh / .cbg, .2cbh / .2cbg)

Survey of 20 November 2026 on the Mega Database 2025 (1,740 texts) and a course database (19 texts,
in Cyrillic). The layout below was checked on the 1,759 texts: reading lands exactly on the end of
each record. Reader: `src/chessbase/cbtexts.*`.

## In the .cbh

46-byte header, then one 46-byte record per game or per text.

| Byte | Meaning |
|---|---|
| 0 | bit 0: record of the database; bit 1: text; bit 7: deleted |
| 1–4 | position of the text in the .cbg (big-endian) |

## In the .cbg

| Field | Size | Meaning |
|---|---|---|
| length | u32 big-endian | bit 31 set (it is a text); the rest: total size of the record |
| version | u16 little-endian | 1: old text; 2: old text with 32-bit lengths; 3: HTML |
| number of titles | u16 | |
| titles | × n | language (u16), length (u16), bytes |
| ? | u8 | 0 or 1 — meaning unknown |
| number of texts | u16 | often 8 (one slot per language) |
| texts | × n | see below |

Text, version 3: language (u16), length (u32), HTML, then a block "length (u32) + bytes" (always
empty in the databases examined).

Text, version 1: language (u16), length (u16), text, then a block "length (u16) + bytes" that
carries the formatting (fonts) and the links; only the labels of the links to games are read. In
the text: `0D` line break, `09` tab, `04` place of a link.

A link to a game, in that block: position of its `04` in the text (u16, counted from 1), `76 00`,
the quoted game (u16 size, then that many bytes whose bytes 1–2 repeat the size), then its label
(u16 length, text: "Leko,P - Kramnik,V  0-1"). The reader puts the label in place of the marker.
Worked out on 30 November 2026 on one database, by comparison with its conversion to `.2cbh` by
ChessBase, which shows the same labels in the same places (179 labels against 183 over 13 texts).
The other kinds of link (tables, positions) are not decoded and their marker is dropped.

Text, version 2: as version 1, with both lengths on 32 bits (no database at hand holds one, so
this reading is not checked on real data).

Languages: 0 English, 1 German, 2 French, 3 Spanish, 4 Italian, 5 Dutch, 6 Portuguese, 7 a text
in no particular language.
Unused language slots contain an HTML page without text (199 or 221 bytes).

Character set: nothing indicates it in the record. The reader takes UTF-8 when the bytes are
valid, otherwise Windows-1251 if there are more bytes ≥ 0xC0 than Latin letters, otherwise
Windows-1252. It is a heuristic.

## In a .2cbh database (ChessBase 17 and 18)

Checked on 30 November 2026 on a 13-text database that ChessBase converted from a `.cbh` one:
same titles, same texts. Reader: `texts_v2`
in `src/chessbase/bridge/src/lib.rs`, exposed as `cbb_texts`.

In the `.2cbh` (192-byte header, then one 192-byte record per game or text), a text has byte 2
equal to 1 and bit 1 of byte 0 set (bit 7: deleted):

| Byte | Meaning |
|---|---|
| 0x08 | position of the text in the .2cbg (u64) |
| 0x10, 0x18, 0x20 | tournament, source, author (entity numbers, u64) |
| 0x28 | title: number of an entity of type 5 in the .2lid (u64) |

In the `.2cbg`, the record has the same frame as a game's and the mark `00 10`; its content:

| Field | Size | Meaning |
|---|---|---|
| version | u16 | 5 |
| size | u32 | bytes that follow |
| number of languages | u32 | often 7 or 8 |
| per language | | country code (u32), length (u32), HTML |

The title entity: number of titles (u32), then per title country code (u32), length (u32), text.

Languages are ChessBase country codes: 42 English, 43 Spanish, 49 French, 53 German, 70 Italian,
103 Dutch, 117 Portuguese; 0 also occurs. A language that was not written holds an empty entry or
an HTML page without text.

Character set: UTF-8 most of the time, but not always (a "½" stored as the single byte `BD` in
one text of the test database). The reader takes UTF-8 when valid, otherwise the Windows page the
HTML declares (`charset=windows-125x`), otherwise 1251 or 1252 by the same heuristic as above.

## Pictures

A page names its pictures from the database's folder (`src="World-ch.html/Mega_e.png"`): they are
the files of the `<database>.html` folder. The text window resolves them; the converted database
keeps the plain text only.

## What is not done

- Links from the texts to the games: their label is kept as text, the link itself is not.
- Formatting of the old texts: ignored.
- Pictures: displayed in the text window, not taken over into the converted database.

The author, the source and the tournament of a text (numbers at bytes 13, 10 and 7 of its `.cbh`
header, at 0x20, 0x18 and 0x10 of its `.2cbh` header) go into the converted game as the tags
`Annotator`, `SourceTitle` and `TextEvent`.

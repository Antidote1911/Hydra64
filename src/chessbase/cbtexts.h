#pragma once

#include <QList>
#include <QString>

// Texts of a ChessBase database (.cbh): introductions, lessons, tournament reports. They are
// separate records, stored among the games. Those of a .cbh database are read here directly
// from the .cbh and .cbg files; those of a .2cbh database (ChessBase 17 and 18) by the Rust bridge
// (cbb_texts). Formats described in docs/chessbase-texts.md.
struct CbText {
    quint32 record = 0;      // number of the record in the database (1, 2, …)
    quint32 gamesBefore = 0; // (non-deleted) games placed before it
    QString title;
    QString html;            // formatted text (old texts are converted)
    QString author, source, event; // who wrote it, title of its source, title of its tournament (often empty)
    QString plain() const;   // plain text, for a comment
};

namespace cbtexts {

enum Language { English = 0, German = 1, French = 2, Spanish = 3, Italian = 4, Dutch = 5, Portuguese = 6 };

// Non-deleted texts of the database, in order; the `language` version of each if it exists
// and is not empty, otherwise the English one, otherwise the longest. False if the files are unreadable.
// `cbhPath`: a .cbh or .2cbh file.
bool read(const QString& cbhPath, int language, QList<CbText>& out, QString* error = nullptr);
// Number of texts, without reading them (walk of the .cbh).
int count(const QString& cbhPath);
// Language of the texts according to the interface's.
int interfaceLanguage();
// Plain text of a simple HTML (tags removed, paragraphs separated, entities decoded).
QString htmlToPlain(const QString& html);

} // namespace cbtexts

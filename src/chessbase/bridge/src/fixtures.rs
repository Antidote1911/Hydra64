//! Bases ChessBase miniatures, écrites par les tests eux-mêmes, puis relues par le pont comme
//! n'importe quelle base : une `.cbh` et une `.2cbh` d'une partie et d'un texte chacune, avec les
//! annotations et les champs d'en-tête que l'export PGN de ChessBase laisse de côté.
//!
//! Les fichiers suivent les dispositions décrites dans `docs/chessbase-texts.md` et dans les
//! commentaires de `lib.rs` ; rien n'y vient d'une base réelle.

use super::*;
use std::path::PathBuf;

/// Dossier temporaire d'un test, supprimé à la fin.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("hydra64-cbbridge-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }
    fn write(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.0.join(name), bytes).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Une base ouverte par le pont, fermée à la fin.
struct Open(*mut CbbDb);

impl Open {
    fn new(path: &std::path::Path) -> Open {
        let c = CString::new(path.to_str().unwrap()).unwrap();
        let mut err = [0 as c_char; 400];
        let db = cbb_open(c.as_ptr(), err.as_mut_ptr(), err.len());
        assert!(!db.is_null(), "{}", unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
        Open(db)
    }
    fn take(text: *mut c_char) -> String {
        assert!(!text.is_null());
        let s = unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned();
        cbb_free_string(text);
        s
    }
    fn pgn(&self, row: u32) -> String {
        let mut err = [0 as c_char; 400];
        let text = cbb_game_pgn(self.0, row, err.as_mut_ptr(), err.len());
        assert!(!text.is_null(), "{}", unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
        Open::take(text)
    }
    fn tags(&self, row: u32) -> Vec<String> {
        Open::take(cbb_extra_tags(self.0, row)).lines().map(|l| l.replace('\t', "=")).collect()
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        cbb_close(self.0);
    }
}

fn date(year: u32, month: u32, day: u32) -> u32 {
    year << 9 | month << 5 | day
}

fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes[at..at + value.len()].copy_from_slice(value);
}

// ---------------------------------------------------------------- base classique (.cbh)

/// Fichier d'entités : en-tête de 28 octets, puis des enregistrements de 9 octets d'arbre et
/// `size` octets de données.
fn entity_file(size: usize, records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for word in [records.len() as i32, 0, 1_234_567_890, size as i32, -1, records.len() as i32, 0] {
        out.extend(word.to_le_bytes());
    }
    for record in records {
        out.extend((-1i32).to_le_bytes());
        out.extend((-1i32).to_le_bytes());
        out.push(0);
        let mut data = record.clone();
        data.resize(size, 0);
        out.extend(data);
    }
    out
}

/// Fichier des coups ou des annotations : en-tête de 26 octets, puis les enregistrements.
fn stream_file(records: &[Vec<u8>]) -> (Vec<u8>, Vec<u32>) {
    let mut out = vec![0u8; 26];
    let mut offsets = Vec::new();
    for record in records {
        offsets.push(out.len() as u32);
        out.extend(record);
    }
    let size = out.len() as u32;
    put(&mut out, 0, &26u16.to_be_bytes());
    put(&mut out, 2, &size.to_be_bytes());
    put(&mut out, 10, &u64::from(size).to_be_bytes());
    (out, offsets)
}

/// Les coups 1.e4 e5 en mode 0 : chaque code passe par la table, décalé du nombre de coups lus.
fn classic_moves() -> Vec<u8> {
    let table = &cbvault_format::tables::MODE_0;
    let byte = |code: u8, n: u8| (table.iter().position(|&t| t == code).unwrap() as u8).wrapping_add(n);
    let stream = [byte(128, 0), byte(128, 1), byte(255, 2)];
    let mut record = vec![0, 0, 0, (4 + stream.len()) as u8];
    record.extend(stream);
    record
}

fn classic_annotation(position: i32, kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = position.to_be_bytes()[1..].to_vec();
    out.push(kind);
    out.extend(((6 + data.len()) as u16).to_be_bytes());
    out.extend(data);
    out
}

fn classic_annotations(game: u32, items: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = items.concat();
    let mut out = game.to_be_bytes()[1..].to_vec();
    out.extend([1, 0, 0x0e, 0x0e]);
    out.extend(&(items.len() as u32 + 1).to_be_bytes()[1..]);
    out.extend((14 + body.len() as u32).to_be_bytes());
    out.extend(body);
    out
}

/// Un texte en version 3 (HTML) : un titre anglais, une page anglaise et une page française.
fn classic_text() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend(3u16.to_le_bytes());
    body.extend(1u16.to_le_bytes());
    body.extend(0u16.to_le_bytes());
    body.extend(5u16.to_le_bytes());
    body.extend(b"Intro");
    body.push(0);
    body.extend(2u16.to_le_bytes());
    for (language, page) in [(0u16, &b"<html><body><p>Hello</p></body></html>"[..]), (2, b"<html><body><p>Bonjour</p></body></html>")] {
        body.extend(language.to_le_bytes());
        body.extend((page.len() as u32).to_le_bytes());
        body.extend(page);
        body.extend(0u32.to_le_bytes());
    }
    let mut out = (0x8000_0000u32 | (4 + body.len() as u32)).to_be_bytes().to_vec();
    out.extend(body);
    out
}

fn classic_base(folder: &Folder) -> PathBuf {
    let (moves, move_at) = stream_file(&[classic_moves(), classic_text()]);
    // Lien web : taille (u16), adresse et légende précédées de leur longueur.
    let mut link = vec![0u8, 0, 19];
    link.extend(b"https://example.org");
    link.push(0);
    let link_size = link.len() as u16;
    put(&mut link, 0, &link_size.to_le_bytes());
    let (annotations, annotation_at) = stream_file(&[classic_annotations(
        1,
        &[
            classic_annotation(-1, 0x1a, &[1, 2, 3]),
            classic_annotation(0, 0x18, &[2]),
            classic_annotation(0, 0x23, &[1, 0x80, 0x00, 0x80]),
            classic_annotation(1, 0x02, b"\0\0\xd7\xa6h5 \x85g4"),
            classic_annotation(1, 0x14, &[3]),
            classic_annotation(1, 0x15, &[3, 5]),
            classic_annotation(1, 0x1c, &link),
            classic_annotation(1, 0x25, &1500i32.to_be_bytes()),
        ],
    )]);

    let mut headers = vec![0u8; 46 * 3];
    put(&mut headers, 1, &44u16.to_be_bytes());
    put(&mut headers, 3, &46u16.to_be_bytes());
    headers[5] = 1;
    put(&mut headers, 6, &3u32.to_be_bytes());
    put(&mut headers, 0x28, &3u32.to_be_bytes());
    let game = &mut headers[46..92];
    game[0] = 1;
    put(game, 1, &move_at[0].to_be_bytes());
    put(game, 5, &annotation_at[0].to_be_bytes());
    put(game, 0x0c, &[0, 0, 1]); // Noirs : joueur 1
    put(game, 0x18, &date(1999, 5, 2).to_be_bytes()[1..]);
    game[0x1b] = 3; // ligne
    game[0x1c] = 14; // +=
    game[0x1d] = 4;
    put(game, 0x1f, &2500u16.to_be_bytes());
    put(game, 0x21, &2400u16.to_be_bytes());
    game[0x2d] = 1;
    let text = &mut headers[92..138];
    text[0] = 3;
    put(text, 1, &move_at[1].to_be_bytes());

    let name = |text: &str, size: usize| {
        let mut field = text.as_bytes().to_vec();
        field.resize(size, 0);
        field
    };
    let player = |last: &str, first: &str| [name(last, 30), name(first, 20)].concat();
    let mut tournament = [name("Open", 40), name("Paris", 30)].concat();
    tournament.extend(date(1999, 5, 1).to_le_bytes());
    tournament.extend([4 | 0x40, 0, 49, 0, 12, 0b1010, 9, 0]);
    let mut team = name("Club", 45);
    team.extend(2u32.to_le_bytes());
    team.push(1);
    team.extend(1998u32.to_le_bytes());
    team.push(49);

    // En-tête étendu : équipes, genres de classement, étiquette.
    let mut extended = vec![0u8; 32 + 120 * 2];
    put(&mut extended, 0, &11u32.to_le_bytes());
    put(&mut extended, 4, &120u32.to_le_bytes());
    put(&mut extended, 8, &2u32.to_le_bytes());
    let x = &mut extended[32..152];
    put(x, 0, &0i32.to_be_bytes());
    put(x, 4, &(-1i32).to_be_bytes());
    put(x, 0x26, &[0, 1, 0, 2, 0]);
    put(x, 0x2b, b"FIDE");
    put(x, 0x36, &[0, 2, 2, 100, 53]);
    put(x, 0x74, &1i32.to_be_bytes());
    put(&mut extended[152..], 0x74, &(-1i32).to_be_bytes());

    // Complément du tournoi : coordonnées, deux règles de départage, date de fin.
    let mut extra = vec![0u8; 32 + 65];
    put(&mut extra, 0, &3u32.to_le_bytes());
    put(&mut extra, 4, &65u32.to_le_bytes());
    let t = &mut extra[32..];
    put(t, 0, &48.8566f64.to_be_bytes());
    put(t, 8, &2.3522f64.to_be_bytes());
    put(t, 0x32, &[200, 201, 1, 1, 1, 1, 1, 1, 1, 1]);
    t[0x3c] = 2;
    put(t, 0x3d, &date(1999, 5, 9).to_be_bytes());

    folder.write("mini.cbh", &headers);
    folder.write("mini.cbg", &moves);
    folder.write("mini.cba", &annotations);
    folder.write("mini.cbp", &entity_file(58, &[player("Blanc", "A"), player("Noir", "B")]));
    folder.write("mini.cbt", &entity_file(90, &[tournament]));
    folder.write("mini.cbc", &entity_file(53, &[name("", 45)]));
    folder.write("mini.cbs", &entity_file(59, &[name("", 25)]));
    folder.write("mini.cbe", &entity_file(63, &[team]));
    folder.write("mini.cbl", &entity_file(1608, &[Vec::new(), name("Consultation", 200)]));
    folder.write("mini.cbj", &extended);
    folder.write("mini.cbtt", &extra);
    folder.0.join("mini.cbh")
}

#[test]
fn a_classic_database_keeps_what_the_export_leaves_out() {
    let folder = Folder::new("classic");
    let db = Open::new(&classic_base(&folder));
    assert_eq!(cbb_total(db.0), 1, "the text is not a game");
    let pgn = db.pgn(0);
    for expected in [
        "1. e4 ",
        "[%crit middlegame]",
        "[%varcolor #800080 L]",
        "[%pawnstruct 3]",
        "[%path a5 3]",
        "[%weblink \"https://example.org\" \"\"]",
        "[%vst 1500]",
        "[%cbraw 1a 010203]",
        "\u{d7}\u{e026}h5 \u{e00d}g4",
    ] {
        assert!(pgn.contains(expected), "{expected} missing from:\n{pgn}");
    }
    let tags = db.tags(0);
    for expected in [
        "Site=Paris",
        "Round=4",
        "LineEvaluation=$14",
        "WhiteRatingType=blitz",
        "BlackRatingType=national rapid",
        "BlackRatingCountry=#53",
        "GameTag=Consultation",
        "WhiteTeam=Club II",
        "WhiteTeamYear=1998/99",
        "EventType=swiss (rapid)",
        "EventComplete=1",
        "EventScoring=3 points for a win",
        "EventGeo=48.8566,2.3522",
        "EventTieBreak=Sonneborn-Berger, wins",
        "EventEndDate=1999.05.09",
    ] {
        assert!(tags.iter().any(|t| t == expected), "{expected} missing from {tags:?}");
    }
    // Les textes d'une base .cbh sont lus côté C++ (cbtexts.cpp), pas par le pont.
    assert!(cbb_texts(db.0, 0).is_null());
}

// ---------------------------------------------------------------- base .2cbh

/// Enregistrement du .2cbg ou du .2cba : marque fixe, tailles, somme de contrôle, contenu.
fn frame(tag: [u8; 2], content: &[u8]) -> Vec<u8> {
    let mut out = vec![0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11];
    out.extend((content.len() as i32).to_le_bytes());
    out.extend(0i32.to_le_bytes());
    out.extend(cbvault_format::twocbh::frame::checksum(content).to_be_bytes());
    out.extend(tag);
    out.extend(content);
    out.extend((content.len() as i64 + 34).to_le_bytes());
    out
}

fn segment(records: &[Vec<u8>]) -> (Vec<u8>, Vec<u64>) {
    let mut out = vec![0u8; 12];
    let mut offsets = Vec::new();
    for record in records {
        offsets.push(out.len() as u64);
        out.extend(record);
    }
    let size = out.len() as u64;
    put(&mut out, 0, &size.to_le_bytes());
    put(&mut out, 8, &12u16.to_le_bytes());
    out[11] = 5;
    (out, offsets)
}

fn text(s: &str) -> Vec<u8> {
    let mut out = (s.len() as u32).to_le_bytes().to_vec();
    out.extend(s.as_bytes());
    out
}

fn titles(list: &[(u32, &str)]) -> Vec<u8> {
    let mut out = (list.len() as u32).to_le_bytes().to_vec();
    for (language, title) in list {
        out.extend(language.to_le_bytes());
        out.extend(text(title));
    }
    out
}

/// Fichier d'entités .2lid : six genres, le bloc `i` porte l'entité `i` de chacun.
fn entity_blocks(kinds: [Vec<Vec<u8>>; 6]) -> Vec<u8> {
    const SIZES: [usize; 6] = [1024, 1120, 220, 1024, 314, 532];
    let mut out = Vec::new();
    out.extend(184i32.to_be_bytes());
    out.extend(6i32.to_be_bytes());
    for (size, list) in SIZES.iter().zip(&kinds) {
        out.extend((*size as i32).to_be_bytes());
        out.extend((list.len() as i64).to_be_bytes());
        out.extend((-1i64).to_be_bytes());
    }
    out.resize(184, 0);
    let blocks = kinds.iter().map(Vec::len).max().unwrap_or(0);
    for block in 0..blocks {
        for (size, list) in SIZES.iter().zip(&kinds) {
            let mut container = Vec::new();
            if let Some(record) = list.get(block) {
                container.extend((record.len() as i32).to_le_bytes());
                container.extend(record);
            }
            container.resize(*size, 0);
            out.extend(container);
        }
    }
    out
}

fn twocbh_base(folder: &Folder) -> PathBuf {
    // 1.e4 : le pas double du pion e2 est le premier mot de la colonne e (52 mots pour la
    // colonne a, 94 pour chacune des suivantes).
    let e4 = 0xabf1u16 + 52 + 3 * 94;
    let mut words = Vec::new();
    for word in [0xfffc, e4, 0xffff] {
        words.extend(word.to_le_bytes());
    }
    // Texte : `05 00`, taille, nombre de langues, puis par langue code pays, longueur, page.
    let pages: [(u32, &[u8]); 3] =
        [(42, b"<html><body><p>Hello \xbd</p></body></html>"), (49, b"<html><body><p>Bonjour</p></body></html>"), (53, b"")];
    let mut body = (pages.len() as u32).to_le_bytes().to_vec();
    for (language, page) in pages {
        body.extend(language.to_le_bytes());
        body.extend((page.len() as u32).to_le_bytes());
        body.extend(page);
    }
    let mut page_record = vec![5u8, 0];
    page_record.extend((body.len() as u32).to_le_bytes());
    page_record.extend(body);
    let (moves, move_at) = segment(&[frame([1, 0], &words), frame([0, 0x10], &page_record)]);

    // Annotations : blocs (position, nombre, puis genre et données de chacune), fin 7fffffff.
    let mut link = vec![1u8];
    link.extend(text("https://example.org/a]b"));
    link.extend(text("voir"));
    let mut comment = vec![0u8, 0, 0, 0];
    comment.extend(text("\u{2026}e5 et \u{a4}f3"));
    let items: [(u16, Vec<u8>); 6] = [
        (0x18, vec![1]),
        (0x23, vec![0x80, 0x00, 0x80, 2]),
        (0x02, comment),
        (0x1c, link),
        (0x25, 1500i32.to_le_bytes().to_vec()),
        (0x27, vec![7, 8]),
    ];
    let mut content = 0i32.to_le_bytes().to_vec();
    content.extend((items.len() as i32).to_le_bytes());
    for (kind, data) in items {
        content.extend(kind.to_le_bytes());
        content.extend(data);
    }
    content.extend(0x7fff_ffffi32.to_le_bytes());
    let (annotations, annotation_at) = segment(&[frame([0, 0x20], &content)]);

    let mut headers = vec![0u8; 192 * 3];
    put(&mut headers, 0x08, &38u16.to_le_bytes());
    put(&mut headers, 0x0a, &192u16.to_le_bytes());
    headers[0x0d] = 5;
    put(&mut headers, 0x10, &3u32.to_le_bytes());
    let game = &mut headers[192..384];
    put(game, 0, &[1, 0, 1, 1]);
    put(game, 0x08, &move_at[0].to_le_bytes());
    put(game, 0x10, &annotation_at[0].to_le_bytes());
    for (at, id) in [(0x18, 0i64), (0x20, 1), (0x28, 0), (0x30, 2), (0x38, 0), (0x40, 0), (0x48, -1), (0x50, 1)] {
        put(game, at, &id.to_le_bytes());
    }
    game[0x58] = 3;
    game[0x59] = 14;
    put(game, 0x5a, &4u16.to_le_bytes());
    put(game, 0x5e, &7u16.to_le_bytes());
    put(game, 0x60, &2500u16.to_le_bytes());
    put(game, 0x62, &(3u16 | 1 << 3).to_le_bytes());
    put(game, 0x68, b"chess.co");
    put(game, 0x70, &2400u16.to_le_bytes());
    put(game, 0x72, &(2u16 | 3 << 3).to_le_bytes());
    put(game, 0x76, &49u16.to_le_bytes());
    put(game, 0x8a, &1u16.to_le_bytes());
    put(game, 0xbc, &date(2024, 3, 10).to_le_bytes());
    let page = &mut headers[384..576];
    put(page, 0, &[3, 0, 1, 3]);
    put(page, 0x08, &move_at[1].to_le_bytes());
    put(page, 0x20, &1i64.to_le_bytes()); // auteur : joueur 1
    put(page, 0x28, &2i64.to_le_bytes());

    let player = |last: &str, first: &str, fide: i64| {
        let mut out = [text(last), text(first)].concat();
        out.extend([0u8; 8]);
        out.extend((-1i32).to_le_bytes());
        out.extend(8i32.to_le_bytes());
        out.extend(fide.to_le_bytes());
        out
    };
    let mut tournament = [text("Lyon"), text("Open")].concat();
    tournament.extend(date(2024, 3, 9).to_le_bytes());
    tournament.extend([3, 1, 49, 0, 0, 0b0100, 5, 0]);
    tournament.extend(45.764f32.to_le_bytes());
    tournament.extend(4.8357f32.to_le_bytes());
    tournament.extend([0u8; 38]);
    tournament.extend(2u16.to_le_bytes());
    tournament.extend(19u16.to_le_bytes());
    tournament.extend(21u16.to_le_bytes());
    tournament.extend(date(2024, 3, 17).to_le_bytes());
    tournament.extend([0u8; 44]);
    let mut source = [text("Revue"), text("")].concat();
    source.extend([0u8; 12]);
    let mut team = text("Cercle");
    team.extend([0, 0]);
    team.extend(2024u16.to_le_bytes());
    team.push(49);

    folder.write("mini.2cbh", &headers);
    folder.write("mini.2cbg", &moves);
    folder.write("mini.2cba", &annotations);
    folder.write(
        "mini.2lid",
        &entity_blocks([
            vec![player("Blanc", "A", 1234), player("Noir", "B", -1), player("", "", 0)],
            vec![tournament],
            vec![source],
            vec![],
            vec![team],
            vec![titles(&[]), titles(&[(42, "Simul")]), titles(&[(42, "Welcome"), (49, "Bienvenue")])],
        ]),
    );
    folder.0.join("mini.2cbh")
}

#[test]
fn a_twocbh_database_keeps_what_the_export_leaves_out() {
    let folder = Folder::new("twocbh");
    let db = Open::new(&twocbh_base(&folder));
    assert_eq!(cbb_is_twocbh(db.0), 1);
    assert_eq!(cbb_total(db.0), 1, "the text is not a game");
    let pgn = db.pgn(0);
    for expected in [
        "1. e4 ",
        "[%crit opening]",
        "[%varcolor #800080 M]",
        "[%weblink \"https://example.org/a%5Db\" \"voir\"]",
        "[%vst 1500]",
        "[%cbraw 27 0708]",
        "\u{e00d}e5 et \u{e028}f3",
    ] {
        assert!(pgn.contains(expected), "{expected} missing from:\n{pgn}");
    }
    let tags = db.tags(0);
    for expected in [
        "WhiteFideId=1234",
        "Board=7",
        "LineEvaluation=$14",
        "WhiteRatingType=chess.com bullet",
        "BlackRatingType=national rapid",
        "BlackRatingCountry=#49",
        "GameTag=Simul",
        "WhiteTeam=Cercle",
        "WhiteTeamYear=2024",
        "EventType=team-tourn",
        "EventScoring=board points",
        "EventGeo=45.7640,4.8357",
        "EventTieBreak=Sonneborn-Berger, Koya",
        "EventEndDate=2024.03.17",
    ] {
        assert!(tags.iter().any(|t| t == expected), "{expected} missing from {tags:?}");
    }
    // Un identifiant FIDE jamais recherché (−1) n'est pas un identifiant.
    assert!(!tags.iter().any(|t| t.starts_with("BlackFideId")), "{tags:?}");
    assert!(!tags.iter().any(|t| t.starts_with("EventComplete")), "{tags:?}");

    // Le texte : placé après la partie, dans la langue demandée si elle est rédigée.
    let field = |language| Open::take(cbb_texts(db.0, language));
    assert_eq!(field(2), "2\u{1f}1\u{1f}Bienvenue\u{1f}<html><body><p>Bonjour</p></body></html>\u{1f}Noir,B\u{1f}Revue\u{1f}Open\u{1e}");
    // Allemand non rédigé → anglais ; son « ½ » en Windows-1252 est lu comme tel.
    assert_eq!(field(1), "2\u{1f}1\u{1f}Welcome\u{1f}<html><body><p>Hello \u{bd}</p></body></html>\u{1f}Noir,B\u{1f}Revue\u{1f}Open\u{1e}");
}

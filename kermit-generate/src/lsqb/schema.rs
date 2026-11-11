//! The LSQB workload as data: the 14 CSV tables of a `merged-fk` archive, the
//! 17 relations kermit writes from them, which table column feeds which
//! relation column, and the four query rules.
//!
//! The mapping is the spec's § Relations, and the rules are its § Queries
//! byte for byte, so a count here is a count of LSQB's homomorphisms.

use {kermit_bench::LsqbQuery, kermit_ds::RelationHeader};

/// A CSV file of a `merged-fk` archive that kermit reads: 14 of the 21.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Table {
    Comment,
    Post,
    Person,
    City,
    Country,
    Forum,
    Tag,
    TagClass,
    ForumHasMemberPerson,
    CommentHasTagTag,
    PostHasTagTag,
    PersonLikesComment,
    PersonLikesPost,
    PersonKnowsPerson,
}

impl Table {
    /// Every table, in declaration order.
    pub(crate) const ALL: [Table; 14] = [
        Table::Comment,
        Table::Post,
        Table::Person,
        Table::City,
        Table::Country,
        Table::Forum,
        Table::Tag,
        Table::TagClass,
        Table::ForumHasMemberPerson,
        Table::CommentHasTagTag,
        Table::PostHasTagTag,
        Table::PersonLikesComment,
        Table::PersonLikesPost,
        Table::PersonKnowsPerson,
    ];

    /// The file's name under the archive's top directory.
    pub(crate) fn file_name(self) -> &'static str {
        match self {
            | Table::Comment => "Comment.csv",
            | Table::Post => "Post.csv",
            | Table::Person => "Person.csv",
            | Table::City => "City.csv",
            | Table::Country => "Country.csv",
            | Table::Forum => "Forum.csv",
            | Table::Tag => "Tag.csv",
            | Table::TagClass => "TagClass.csv",
            | Table::ForumHasMemberPerson => "Forum_hasMember_Person.csv",
            | Table::CommentHasTagTag => "Comment_hasTag_Tag.csv",
            | Table::PostHasTagTag => "Post_hasTag_Tag.csv",
            | Table::PersonLikesComment => "Person_likes_Comment.csv",
            | Table::PersonLikesPost => "Person_likes_Post.csv",
            | Table::PersonKnowsPerson => "Person_knows_Person.csv",
        }
    }

    /// The file's header line, without its newline: the one the archives of
    /// SF 0.1, 1 and 10 share.
    pub(crate) fn header(self) -> &'static str {
        match self {
            | Table::Comment => {
                "id|hascreator_person|islocatedin_country|replyof_post|replyof_comment"
            },
            | Table::Post => "id|hascreator_person|forum_containerof|islocatedin_country",
            | Table::Person => "id|islocatedin_city",
            | Table::City => "id|ispartof_country",
            | Table::Country => "id|ispartof_continent",
            | Table::Forum => "id|hasmoderator_person",
            | Table::Tag => "id|hastype_tagclass",
            | Table::TagClass => "id|issubclassof_tagclass",
            | Table::ForumHasMemberPerson => "id|hasmember_person",
            | Table::CommentHasTagTag | Table::PostHasTagTag => "id|hastag_tag",
            | Table::PersonLikesComment => "id|likes_comment",
            | Table::PersonLikesPost => "id|likes_post",
            | Table::PersonKnowsPerson => "person1id|person2id",
        }
    }

    /// The number of fields in a row, which is the header's.
    pub(crate) fn width(self) -> usize { self.header().split('|').count() }
}

/// A relation kermit writes: its name, its columns, and the queries whose
/// rules name it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RelationDef {
    /// The relation's name, also its file stem and its name in the rules.
    pub(crate) name: &'static str,
    /// The attribute names, in column order.
    pub(crate) columns: &'static [&'static str],
    /// The queries that read the relation, in `q1` to `q4` order.
    pub(crate) read_by: &'static [LsqbQuery],
}

impl RelationDef {
    /// The header the relation is written under.
    pub(crate) fn header(&self) -> RelationHeader {
        RelationHeader::new(
            self.name,
            self.columns
                .iter()
                .map(|&column| column.to_string())
                .collect(),
        )
    }
}

const fn relation(
    name: &'static str, columns: &'static [&'static str], read_by: &'static [LsqbQuery],
) -> RelationDef {
    RelationDef {
        name,
        columns,
        read_by,
    }
}

/// The 17 relations, in the order they are written.
pub(crate) const RELATIONS: [RelationDef; 17] = [
    relation("country", &["id"], &[LsqbQuery::Q1]),
    relation("forum", &["id"], &[LsqbQuery::Q1]),
    relation("tagclass", &["id"], &[LsqbQuery::Q1]),
    relation("city_ispartof_country", &["city", "country"], &[
        LsqbQuery::Q1,
        LsqbQuery::Q3,
    ]),
    relation("person_islocatedin_city", &["person", "city"], &[
        LsqbQuery::Q1,
        LsqbQuery::Q3,
    ]),
    relation("forum_hasmember_person", &["forum", "person"], &[
        LsqbQuery::Q1,
    ]),
    relation("forum_containerof_post", &["forum", "post"], &[
        LsqbQuery::Q1,
    ]),
    relation("comment_replyof_post", &["comment", "post"], &[
        LsqbQuery::Q1,
        LsqbQuery::Q2,
    ]),
    relation("comment_hastag_tag", &["comment", "tag"], &[LsqbQuery::Q1]),
    relation("tag_hastype_tagclass", &["tag", "tagclass"], &[
        LsqbQuery::Q1,
    ]),
    relation("person_knows_person", &["person1", "person2"], &[
        LsqbQuery::Q2,
        LsqbQuery::Q3,
    ]),
    relation("comment_hascreator_person", &["comment", "person"], &[
        LsqbQuery::Q2,
    ]),
    relation("post_hascreator_person", &["post", "person"], &[
        LsqbQuery::Q2,
    ]),
    relation("message_hastag_tag", &["message", "tag"], &[LsqbQuery::Q4]),
    relation("message_hascreator_person", &["message", "person"], &[
        LsqbQuery::Q4,
    ]),
    relation("comment_replyof_message", &["comment", "message"], &[
        LsqbQuery::Q4,
    ]),
    relation("person_likes_message", &["person", "message"], &[
        LsqbQuery::Q4,
    ]),
];

/// What one row of a table contributes to a relation. Columns are indices
/// into the table's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Emit {
    /// One value: `(column)`.
    Unary { column: usize },
    /// `(from, to)`.
    Pair { from: usize, to: usize },
    /// `(from, to)` then `(to, from)`: a symmetric relation.
    PairBothWays { from: usize, to: usize },
    /// `(from, to)`, only when the `to` field is non-empty (a foreign key
    /// that is NULL in this row contributes nothing).
    PairIfSet { from: usize, to: usize },
}

/// One source of a relation: the table whose rows feed it and what each row
/// emits. A union relation has one `Feed` per source.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Feed {
    /// The table read.
    pub(crate) table: Table,
    /// The name of the relation fed, as in `RELATIONS`.
    pub(crate) relation: &'static str,
    /// What each row contributes.
    pub(crate) emit: Emit,
}

const fn feed(table: Table, relation: &'static str, emit: Emit) -> Feed {
    Feed {
        table,
        relation,
        emit,
    }
}

/// An entity table's id.
const ID: Emit = Emit::Unary {
    column: 0,
};
/// The first two columns, in order.
const PAIR: Emit = Emit::Pair {
    from: 0,
    to: 1,
};

/// Every (table, relation) pair, in `RELATIONS` order and, within a union,
/// in the order the sources are listed in the spec.
pub(crate) const FEEDS: &[Feed] = &[
    feed(Table::Country, "country", ID),
    feed(Table::Forum, "forum", ID),
    feed(Table::TagClass, "tagclass", ID),
    feed(Table::City, "city_ispartof_country", PAIR),
    feed(Table::Person, "person_islocatedin_city", PAIR),
    feed(Table::ForumHasMemberPerson, "forum_hasmember_person", PAIR),
    // `Post[forum_containerof, id]`: the forum is column 2, the post column 0.
    feed(Table::Post, "forum_containerof_post", Emit::Pair {
        from: 2,
        to: 0,
    }),
    feed(Table::Comment, "comment_replyof_post", Emit::PairIfSet {
        from: 0,
        to: 3,
    }),
    feed(Table::CommentHasTagTag, "comment_hastag_tag", PAIR),
    feed(Table::Tag, "tag_hastype_tagclass", PAIR),
    feed(
        Table::PersonKnowsPerson,
        "person_knows_person",
        Emit::PairBothWays {
            from: 0,
            to: 1,
        },
    ),
    feed(Table::Comment, "comment_hascreator_person", PAIR),
    feed(Table::Post, "post_hascreator_person", PAIR),
    feed(Table::CommentHasTagTag, "message_hastag_tag", PAIR),
    feed(Table::PostHasTagTag, "message_hastag_tag", PAIR),
    feed(Table::Comment, "message_hascreator_person", PAIR),
    feed(Table::Post, "message_hascreator_person", PAIR),
    // A comment replies to a post (column 3) or to a comment (column 4).
    feed(Table::Comment, "comment_replyof_message", Emit::PairIfSet {
        from: 0,
        to: 3,
    }),
    feed(Table::Comment, "comment_replyof_message", Emit::PairIfSet {
        from: 0,
        to: 4,
    }),
    feed(Table::PersonLikesComment, "person_likes_message", PAIR),
    feed(Table::PersonLikesPost, "person_likes_message", PAIR),
];

/// The Datalog rule of `query`, the spec's § Queries without its label. Every
/// variable is in the head, so a count is the number of homomorphisms.
pub(crate) fn rule(query: LsqbQuery) -> &'static str {
    match query {
        | LsqbQuery::Q1 => concat!(
            "Q(Co, Ci, P, F, Po, Cm, T, Tc) :- country(Co), city_ispartof_country(Ci, Co), ",
            "person_islocatedin_city(P, Ci), forum_hasmember_person(F, P), forum(F), ",
            "forum_containerof_post(F, Po), comment_replyof_post(Cm, Po), ",
            "comment_hastag_tag(Cm, T), tag_hastype_tagclass(T, Tc), tagclass(Tc).",
        ),
        | LsqbQuery::Q2 => concat!(
            "Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1), ",
            "comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).",
        ),
        | LsqbQuery::Q3 => concat!(
            "Q(CiA, Co, CiB, CiC, PA, PB, PC) :- city_ispartof_country(CiA, Co), ",
            "city_ispartof_country(CiB, Co), city_ispartof_country(CiC, Co), ",
            "person_islocatedin_city(PA, CiA), person_islocatedin_city(PB, CiB), ",
            "person_islocatedin_city(PC, CiC), person_knows_person(PA, PB), ",
            "person_knows_person(PB, PC), person_knows_person(PC, PA).",
        ),
        | LsqbQuery::Q4 => concat!(
            "Q(M, T, P, Cm, L) :- message_hastag_tag(M, T), message_hascreator_person(M, P), ",
            "comment_replyof_message(Cm, M), person_likes_message(L, M).",
        ),
    }
}

/// What a query's `expected` counts, for `benchmark.yml`.
pub(crate) fn query_description(query: LsqbQuery) -> &'static str {
    match query {
        | LsqbQuery::Q1 => {
            "a 9-join path from a country to a tag class through a forum, a post, a reply and its \
             tag"
        },
        | LsqbQuery::Q2 => {
            "a 4-cycle: a comment by one person replying to a post by a person they know"
        },
        | LsqbQuery::Q3 => "a triangle of knows edges between people in cities of one country",
        | LsqbQuery::Q4 => "a star around a message: its tag, its creator, a reply and a like",
    }
}

/// The relations any of `queries` reads, in `RELATIONS` order.
pub(crate) fn relations_read_by(queries: &[LsqbQuery]) -> Vec<&'static RelationDef> {
    let all: &'static [RelationDef] = &RELATIONS;
    all.iter()
        .filter(|relation| relation.read_by.iter().any(|query| queries.contains(query)))
        .collect()
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        kermit_bench::LsqbQuery,
        kermit_parser::{JoinQuery, Term},
        std::collections::BTreeSet,
    };

    #[test]
    fn every_table_has_its_file_and_width() {
        let expected = [
            (Table::Comment, "Comment.csv", 5),
            (Table::Post, "Post.csv", 4),
            (Table::Person, "Person.csv", 2),
            (Table::City, "City.csv", 2),
            (Table::Country, "Country.csv", 2),
            (Table::Forum, "Forum.csv", 2),
            (Table::Tag, "Tag.csv", 2),
            (Table::TagClass, "TagClass.csv", 2),
            (Table::ForumHasMemberPerson, "Forum_hasMember_Person.csv", 2),
            (Table::CommentHasTagTag, "Comment_hasTag_Tag.csv", 2),
            (Table::PostHasTagTag, "Post_hasTag_Tag.csv", 2),
            (Table::PersonLikesComment, "Person_likes_Comment.csv", 2),
            (Table::PersonLikesPost, "Person_likes_Post.csv", 2),
            (Table::PersonKnowsPerson, "Person_knows_Person.csv", 2),
        ];
        let listed: Vec<Table> = expected.iter().map(|&(table, ..)| table).collect();
        assert_eq!(Table::ALL.to_vec(), listed);
        for (table, file, width) in expected {
            assert_eq!(table.file_name(), file, "{table:?}");
            assert_eq!(table.width(), width, "{table:?}");
            assert_eq!(table.header().split('|').count(), width, "{table:?}");
            assert!(table.header().starts_with("id|") || table == Table::PersonKnowsPerson);
        }
        assert_eq!(
            Table::ALL.into_iter().collect::<BTreeSet<_>>().len(),
            14,
            "each table is listed once"
        );
    }

    #[test]
    fn relations_follow_the_spec_table() {
        let expected: [(&str, &[&str]); 17] = [
            ("country", &["id"]),
            ("forum", &["id"]),
            ("tagclass", &["id"]),
            ("city_ispartof_country", &["city", "country"]),
            ("person_islocatedin_city", &["person", "city"]),
            ("forum_hasmember_person", &["forum", "person"]),
            ("forum_containerof_post", &["forum", "post"]),
            ("comment_replyof_post", &["comment", "post"]),
            ("comment_hastag_tag", &["comment", "tag"]),
            ("tag_hastype_tagclass", &["tag", "tagclass"]),
            ("person_knows_person", &["person1", "person2"]),
            ("comment_hascreator_person", &["comment", "person"]),
            ("post_hascreator_person", &["post", "person"]),
            ("message_hastag_tag", &["message", "tag"]),
            ("message_hascreator_person", &["message", "person"]),
            ("comment_replyof_message", &["comment", "message"]),
            ("person_likes_message", &["person", "message"]),
        ];
        let actual: Vec<(&str, &[&str])> = RELATIONS
            .iter()
            .map(|relation| (relation.name, relation.columns))
            .collect();
        assert_eq!(actual, expected);
        let header = RELATIONS[3].header();
        assert_eq!(header.name(), "city_ispartof_country");
        assert_eq!(header.attrs(), ["city", "country"]);
        assert_eq!(header.arity(), 2);
    }

    fn parsed(query: LsqbQuery) -> JoinQuery { rule(query).parse().unwrap() }

    #[test]
    fn the_rules_are_the_specs_text() {
        let expected = [
            (
                LsqbQuery::Q1,
                "Q(Co, Ci, P, F, Po, Cm, T, Tc) :- country(Co), city_ispartof_country(Ci, Co), \
                 person_islocatedin_city(P, Ci), forum_hasmember_person(F, P), forum(F), \
                 forum_containerof_post(F, Po), comment_replyof_post(Cm, Po), \
                 comment_hastag_tag(Cm, T), tag_hastype_tagclass(T, Tc), tagclass(Tc).",
            ),
            (
                LsqbQuery::Q2,
                "Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, \
                 P1), comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).",
            ),
            (
                LsqbQuery::Q3,
                "Q(CiA, Co, CiB, CiC, PA, PB, PC) :- city_ispartof_country(CiA, Co), \
                 city_ispartof_country(CiB, Co), city_ispartof_country(CiC, Co), \
                 person_islocatedin_city(PA, CiA), person_islocatedin_city(PB, CiB), \
                 person_islocatedin_city(PC, CiC), person_knows_person(PA, PB), \
                 person_knows_person(PB, PC), person_knows_person(PC, PA).",
            ),
            (
                LsqbQuery::Q4,
                "Q(M, T, P, Cm, L) :- message_hastag_tag(M, T), message_hascreator_person(M, P), \
                 comment_replyof_message(Cm, M), person_likes_message(L, M).",
            ),
        ];
        for (query, text) in expected {
            assert_eq!(rule(query), text, "{}", query.name());
        }
    }

    #[test]
    fn every_rule_parses_and_uses_relations_at_their_arity() {
        let atoms = [10, 4, 9, 4];
        for (query, atoms) in LsqbQuery::ALL.into_iter().zip(atoms) {
            let parsed = parsed(query);
            assert_eq!(parsed.head.name, "Q", "{}", query.name());
            assert_eq!(parsed.body.len(), atoms, "{}", query.name());
            for atom in &parsed.body {
                let relation = RELATIONS
                    .iter()
                    .find(|relation| relation.name == atom.name)
                    .unwrap_or_else(|| panic!("{}: unknown relation {}", query.name(), atom.name));
                assert_eq!(
                    atom.terms.len(),
                    relation.columns.len(),
                    "{}: {}",
                    query.name(),
                    atom
                );
            }
        }
    }

    #[test]
    fn every_rule_variable_is_in_the_head() {
        let variables = |terms: &[Term]| -> BTreeSet<String> {
            terms
                .iter()
                .map(|term| match term {
                    | Term::Var(name) => name.clone(),
                    | other => panic!("a rule term must be a variable, found {other:?}"),
                })
                .collect()
        };
        for query in LsqbQuery::ALL {
            let parsed = parsed(query);
            let head = variables(&parsed.head.terms);
            assert_eq!(head.len(), parsed.head.terms.len(), "{}", query.name());
            let body: BTreeSet<String> = parsed
                .body
                .iter()
                .flat_map(|atom| variables(&atom.terms))
                .collect();
            assert_eq!(head, body, "{}", query.name());
        }
    }

    #[test]
    fn each_relation_is_read_by_the_queries_whose_rules_name_it() {
        for relation in &RELATIONS {
            let naming: Vec<LsqbQuery> = LsqbQuery::ALL
                .into_iter()
                .filter(|&query| {
                    parsed(query)
                        .body
                        .iter()
                        .any(|atom| atom.name == relation.name)
                })
                .collect();
            assert!(!naming.is_empty(), "{} is read by no query", relation.name);
            assert_eq!(relation.read_by, naming, "{}", relation.name);
        }
    }

    /// The source columns of a feed, by index into its table's header.
    fn read_columns(emit: Emit) -> Vec<usize> {
        match emit {
            | Emit::Unary {
                column,
            } => vec![column],
            | Emit::Pair {
                from,
                to,
            }
            | Emit::PairBothWays {
                from,
                to,
            }
            | Emit::PairIfSet {
                from,
                to,
            } => vec![from, to],
        }
    }

    #[test]
    fn feeds_read_the_source_columns_the_spec_names() {
        let expected: [(&str, &str, &[&str]); 21] = [
            ("country", "Country.csv", &["id"]),
            ("forum", "Forum.csv", &["id"]),
            ("tagclass", "TagClass.csv", &["id"]),
            ("city_ispartof_country", "City.csv", &[
                "id",
                "ispartof_country",
            ]),
            ("person_islocatedin_city", "Person.csv", &[
                "id",
                "islocatedin_city",
            ]),
            ("forum_hasmember_person", "Forum_hasMember_Person.csv", &[
                "id",
                "hasmember_person",
            ]),
            ("forum_containerof_post", "Post.csv", &[
                "forum_containerof",
                "id",
            ]),
            ("comment_replyof_post", "Comment.csv", &[
                "id",
                "replyof_post",
            ]),
            ("comment_hastag_tag", "Comment_hasTag_Tag.csv", &[
                "id",
                "hastag_tag",
            ]),
            ("tag_hastype_tagclass", "Tag.csv", &[
                "id",
                "hastype_tagclass",
            ]),
            ("person_knows_person", "Person_knows_Person.csv", &[
                "person1id",
                "person2id",
            ]),
            ("comment_hascreator_person", "Comment.csv", &[
                "id",
                "hascreator_person",
            ]),
            ("post_hascreator_person", "Post.csv", &[
                "id",
                "hascreator_person",
            ]),
            ("message_hastag_tag", "Comment_hasTag_Tag.csv", &[
                "id",
                "hastag_tag",
            ]),
            ("message_hastag_tag", "Post_hasTag_Tag.csv", &[
                "id",
                "hastag_tag",
            ]),
            ("message_hascreator_person", "Comment.csv", &[
                "id",
                "hascreator_person",
            ]),
            ("message_hascreator_person", "Post.csv", &[
                "id",
                "hascreator_person",
            ]),
            ("comment_replyof_message", "Comment.csv", &[
                "id",
                "replyof_post",
            ]),
            ("comment_replyof_message", "Comment.csv", &[
                "id",
                "replyof_comment",
            ]),
            ("person_likes_message", "Person_likes_Comment.csv", &[
                "id",
                "likes_comment",
            ]),
            ("person_likes_message", "Person_likes_Post.csv", &[
                "id",
                "likes_post",
            ]),
        ];
        let actual: Vec<(&str, &str, Vec<&str>)> = FEEDS
            .iter()
            .map(|feed| {
                let header: Vec<&str> = feed.table.header().split('|').collect();
                let columns = read_columns(feed.emit)
                    .into_iter()
                    .map(|column| header[column])
                    .collect();
                (feed.relation, feed.table.file_name(), columns)
            })
            .collect();
        let expected: Vec<(&str, &str, Vec<&str>)> = expected
            .iter()
            .map(|&(relation, file, columns)| (relation, file, columns.to_vec()))
            .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn feeds_fit_their_table_and_their_relation() {
        for feed in FEEDS {
            let relation = RELATIONS
                .iter()
                .find(|relation| relation.name == feed.relation)
                .unwrap_or_else(|| panic!("{feed:?} feeds an unknown relation"));
            let columns = read_columns(feed.emit);
            assert_eq!(columns.len(), relation.columns.len(), "{feed:?}");
            assert!(
                columns.iter().all(|&column| column < feed.table.width()),
                "{feed:?} reads past its table's {} columns",
                feed.table.width()
            );
        }
    }

    #[test]
    fn emit_kinds_follow_the_relation_semantics() {
        for feed in FEEDS {
            let ok = match feed.relation {
                | "country" | "forum" | "tagclass" => {
                    matches!(feed.emit, Emit::Unary {
                        column: 0
                    })
                },
                | "person_knows_person" => {
                    matches!(feed.emit, Emit::PairBothWays {
                        from: 0,
                        to: 1
                    })
                },
                | "comment_replyof_post" => {
                    matches!(feed.emit, Emit::PairIfSet {
                        from: 0,
                        to: 3
                    })
                },
                | "comment_replyof_message" => {
                    matches!(feed.emit, Emit::PairIfSet {
                        from: 0,
                        to: 3 | 4
                    })
                },
                | "forum_containerof_post" => matches!(feed.emit, Emit::Pair {
                    from: 2,
                    to: 0
                }),
                | _ => matches!(feed.emit, Emit::Pair {
                    from: 0,
                    to: 1
                }),
            };
            assert!(ok, "{feed:?}");
        }
    }

    #[test]
    fn every_relation_has_a_feed() {
        for relation in &RELATIONS {
            assert!(
                FEEDS.iter().any(|feed| feed.relation == relation.name),
                "{} has no feed",
                relation.name
            );
        }
    }

    #[test]
    fn relations_read_by_lists_in_relations_order() {
        let names = |queries: &[LsqbQuery]| -> Vec<&'static str> {
            relations_read_by(queries)
                .into_iter()
                .map(|relation| relation.name)
                .collect()
        };
        let q2 = [
            "comment_replyof_post",
            "person_knows_person",
            "comment_hascreator_person",
            "post_hascreator_person",
        ];
        assert_eq!(names(&[LsqbQuery::Q2]), q2);
        assert_eq!(names(&[LsqbQuery::Q4]), [
            "message_hastag_tag",
            "message_hascreator_person",
            "comment_replyof_message",
            "person_likes_message",
        ]);
        let q2_and_q3 = [
            "city_ispartof_country",
            "person_islocatedin_city",
            "comment_replyof_post",
            "person_knows_person",
            "comment_hascreator_person",
            "post_hascreator_person",
        ];
        assert_eq!(names(&[LsqbQuery::Q3, LsqbQuery::Q2]), q2_and_q3);
        assert_eq!(names(&[LsqbQuery::Q2, LsqbQuery::Q3]), q2_and_q3);
        assert_eq!(names(&LsqbQuery::ALL).len(), 17);
        assert!(names(&[]).is_empty());
    }

    #[test]
    fn query_descriptions_are_distinct() {
        let descriptions: BTreeSet<&str> =
            LsqbQuery::ALL.into_iter().map(query_description).collect();
        assert_eq!(descriptions.len(), 4);
        assert!(descriptions.iter().all(|text| !text.is_empty()));
        assert!(query_description(LsqbQuery::Q3).starts_with("a triangle"));
    }
}

//! One query over a [`Catalog`], in three steps. `prepare` runs once and is not
//! timed: it validates the query, gives each body atom an access, plans over
//! the accesses and decides which indexes the plan reads (`plan_query`, which
//! the `planning` metric times on its own), then counts each index's rows.
//! `build` and `execute` are what a benchmark times: `build` copies each index
//! out of the catalog's flat tuples, and `execute` joins them.

use {
    super::{validate_query, Catalog, JoinError},
    kermit_algos::{
        canonical_names, distinct_per_column, extract_accesses, plan_indexes,
        plan_indexes_with_join_order, rewrite_placeholders, Access, CatalogStats, ExecutedQuery,
        IndexPlan, IndexSpec, JoinAlgo, JoinQuery, Planner, QueryPlan, RelationStats,
        StatisticsLevel, ACCESS_PREFIX, INDEX_ID_PREFIX,
    },
    kermit_ds::{Relation, RelationHeader, TrieLevels, TupleView, Tuples},
    kermit_iters::JoinIterable,
    std::collections::BTreeMap,
};

/// What a [`Prepared`] expects of the catalog it is used with: `prepare`
/// checked it, so a missing relation means another catalog was passed.
const CATALOG_HOLDS: &str =
    "`prepare` checked that the catalog holds every relation the query reads";

/// A query planned over a [`Catalog`]: what [`prepare`] decides, and all that
/// building and executing need besides the catalog itself.
///
/// It holds the executed query (the head as written, and one atom per body atom
/// that binds a variable, named `#0`, `#1`, … after the index it reads, over
/// its variables in plan order), the plan for that query, the index specs, and
/// the constant checks (the atoms with no variable, which only count rows). It
/// borrows nothing, and is meant for the catalog it was prepared over.
#[derive(Clone, Debug)]
pub struct Prepared {
    executed: ExecutedQuery,
    indexes: Vec<IndexSpec>,
    /// The rows `indexes[id]`'s view admits, counted by `prepare`.
    index_rows: Vec<usize>,
    checks: Vec<Access>,
    head_len: usize,
    /// The executed query's variable count, computed once by `prepare`.
    assignment_width: usize,
    /// The policy the index specs were planned under (#116).
    levels: TrieLevels,
}

impl Prepared {
    /// The executed query: the head as written, and one atom `#<id>` per body
    /// atom that binds a variable.
    pub fn query(&self) -> &JoinQuery { self.executed.query() }

    /// The plan for [`query`](Self::query); it validates against it.
    pub fn plan(&self) -> &QueryPlan { self.executed.plan() }

    /// The executed query, with its analysis and plan: what
    /// [`execute`] hands the join.
    pub fn executed(&self) -> &ExecutedQuery { &self.executed }

    /// The indexes the query reads, `indexes()[id]` being `#<id>`. Identical
    /// specs are merged, so an atom list that reads one relation one way
    /// builds it once.
    pub fn indexes(&self) -> &[IndexSpec] { &self.indexes }

    /// The rows each index's view admits, `index_rows()[id]` being `#<id>`'s,
    /// counted by `prepare`.
    pub fn index_rows(&self) -> &[usize] { &self.index_rows }

    /// The atoms with no variable, in body order. Each only has to count the
    /// rows its constants admit.
    pub fn checks(&self) -> &[Access] { &self.checks }

    /// The number of head terms: the length of the prefix of each joined row
    /// that `execute` lends to its sink.
    pub fn head_len(&self) -> usize { self.head_len }

    /// The executed query's variable count: the width of the rows
    /// [`execute_assignments`] lends, whose column `i` is the variable
    /// `canonical_names(self.query())[i]`. The head's variables come first, so
    /// this is at least [`head_len`](Self::head_len), and it exceeds it by the
    /// body-only variables (the fresh `K<n>` of each `_` included). A query of
    /// checks has none.
    ///
    /// Computed once, in [`prepare`], from the executed query.
    pub fn assignment_width(&self) -> usize { self.assignment_width }

    /// The trie-level policy [`prepare`] planned the index specs under: the
    /// policy of the structure the query is meant to be built as (#116).
    pub fn trie_levels(&self) -> TrieLevels { self.levels }

    /// The plan's variable order, by name: the executed query's variables in
    /// the order the join binds them. For one catalog and query it identifies
    /// the whole plan, since [`plan_indexes`] derives every index spec and the
    /// executed query from it. Reports record it as the `plan` axis.
    pub fn variable_order(&self) -> Vec<String> {
        let names = canonical_names(self.executed.query());
        self.executed
            .plan()
            .variable_ordering
            .iter()
            .map(|&variable| names[variable].clone())
            .collect()
    }

    /// The answer's header: named after the head predicate, with one attribute
    /// per head term, in head order. [`prepare`] validated the head, so the
    /// terms are distinct variables and the attributes are their names; an
    /// empty head gives no attributes. Paired with the answer's rows, it is
    /// the form a [`Catalog`] is built from.
    ///
    /// Built from the executed query's head on each call rather than stored,
    /// so [`execute`], which reads a `Prepared` in the timed region, sees no
    /// new field.
    pub fn answer_header(&self) -> RelationHeader {
        let head = &self.executed.query().head;
        RelationHeader::new(
            &head.name,
            head.terms.iter().map(ToString::to_string).collect(),
        )
    }

    /// The distinct relations the query reads: those of its indexes in id
    /// order, then those of its checks, each at its first appearance.
    pub fn relations(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        let read = self
            .indexes
            .iter()
            .map(|spec| spec.relation.as_str())
            .chain(self.checks.iter().map(|check| check.relation.as_str()));
        for name in read {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }
}

/// A query planned over a [`Catalog`]: everything [`prepare`] decides, before
/// it counts each index's rows for the report. [`plan_query`] makes one and
/// only [`prepare`] reads it, so it has no accessors: a caller that wants to
/// build or execute goes through [`prepare`].
#[derive(Clone, Debug)]
pub struct PlannedQuery {
    executed: ExecutedQuery,
    indexes: Vec<IndexSpec>,
    checks: Vec<Access>,
    head_len: usize,
    assignment_width: usize,
    levels: TrieLevels,
}

/// Validates `query` against `catalog` and plans it: [`prepare`] without the
/// count of each index's rows, which only the report reads. It is what the
/// `planning` metric times, so that the metric holds the planner's work and
/// none of the report's.
///
/// The steps, in order: [`validate_query`]; rewrite each `_` into a fresh
/// variable; extract one access per body atom; refuse a planner that reads more
/// statistics than the catalog gathered; take each access's statistics (an
/// unfiltered access is its relation's, a filtered one is counted by scanning
/// the relation through its filter); plan the query of accesses (under
/// [`TrieLevels::ProbeKeys`] the planner also chooses the join order); and turn
/// that plan into index specs.
///
/// An index is built in plan order, so no stored column order constrains the
/// plan: the statistics carry no policy, and `planner` plans over them
/// freely.
///
/// `levels` is the policy of the structure that will build the indexes
/// ([`Relation::TRIE_LEVELS`]), which decides each spec's level count
/// (#116). [`build`] refuses a structure with another.
///
/// # Errors
///
/// The [`JoinError`] [`validate_query`] would return, or
/// [`JoinError::MissingStatistics`] when `planner` reads statistics the catalog
/// does not hold; in both cases nothing has been planned.
pub fn plan_query(
    catalog: &Catalog, query: &JoinQuery, planner: &Planner, levels: TrieLevels,
) -> Result<PlannedQuery, JoinError> {
    validate_query(query, catalog)?;

    let rewritten = rewrite_placeholders(query.clone());
    let access_query = extract_accesses(&rewritten)?;

    // The plan comes from the catalog's statistics, so the planner (its
    // optimiser and its join-order optimiser) must not read more than the
    // catalog gathered when it was built.
    let required = planner.required_statistics();
    if required > catalog.level() {
        return Err(JoinError::MissingStatistics {
            required,
            available: catalog.level(),
        });
    }

    let access_stats: BTreeMap<String, RelationStats> = access_query
        .accesses
        .iter()
        .enumerate()
        .map(|(k, access)| {
            let id = format!("{ACCESS_PREFIX}{k}");
            (id, access_statistics(catalog, access, required))
        })
        .collect();
    let stats = CatalogStats::for_query(&access_query.query, |id| access_stats.get(id).cloned());
    let ordering = planner.plan(&access_query.query, &stats);

    let IndexPlan {
        query: executed,
        indexes,
    } = match levels {
        | TrieLevels::ProbeKeys => {
            let order = planner.join_order(&access_query.query, &ordering, &stats);
            plan_indexes_with_join_order(&access_query, &ordering, &order)
        },
        | _ => plan_indexes(&access_query, &ordering, levels),
    };

    let assignment_width = canonical_names(executed.query()).len();

    Ok(PlannedQuery {
        executed,
        indexes,
        checks: access_query.checks,
        head_len: query.head.terms.len(),
        assignment_width,
        levels,
    })
}

/// Validates `query` against `catalog` and plans it ([`plan_query`], whose
/// steps and `levels` these are), then counts the rows each index's view
/// admits: the untimed part of running a query.
///
/// # Errors
///
/// Those of [`plan_query`]; nothing has been planned or counted.
pub fn prepare(
    catalog: &Catalog, query: &JoinQuery, planner: &Planner, levels: TrieLevels,
) -> Result<Prepared, JoinError> {
    let PlannedQuery {
        executed,
        indexes,
        checks,
        head_len,
        assignment_width,
        levels,
    } = plan_query(catalog, query, planner, levels)?;

    // Counted here, untimed, for the report's `index_rows`, so reporting adds
    // no scan to the timed build. (A filtered build still counts before it
    // copies, by design: `TupleView::materialize` sizes its copy exactly.)
    // This is a pass of its own over each index's view: `access_statistics`
    // counted per access, before identical specs were merged, and scanned
    // only the filtered ones and only for the planner, so none of its counts
    // are reused. It is the one step of `prepare` that is not planning, which
    // is why `plan_query` stops before it.
    let index_rows: Vec<usize> = indexes
        .iter()
        .map(|spec| spec.view(tuples_of(catalog, &spec.relation)).count())
        .collect();

    Ok(Prepared {
        executed,
        indexes,
        index_rows,
        checks,
        head_len,
        assignment_width,
        levels,
    })
}

/// The rows of `relation` in `catalog`.
fn tuples_of<'c>(catalog: &'c Catalog, relation: &str) -> &'c Tuples {
    catalog.tuples(relation).expect(CATALOG_HOLDS)
}

/// The statistics the planner reads for `access`. An access that keeps every
/// row and column is its relation's catalog entry. Any other is scanned through
/// its view: the rows it admits, and, when `level` asks for them, the distinct
/// values in each column it keeps.
fn access_statistics(catalog: &Catalog, access: &Access, level: StatisticsLevel) -> RelationStats {
    let tuples = tuples_of(catalog, &access.relation);
    let view = TupleView::new(tuples, access.filter.clone(), access.columns.clone());
    if view.is_identity() {
        return catalog
            .statistics(&access.relation)
            .expect(CATALOG_HOLDS)
            .clone();
    }
    let stats = RelationStats::new(view.count(), view.arity());
    if level < StatisticsLevel::ColumnDistinct {
        return stats;
    }
    stats.with_column_distinct(distinct_per_column(view.arity(), |visit| {
        view.for_each(visit)
    }))
}

/// The header of `spec`'s index: named for the relation, with the attributes of
/// `base` at the spec's columns, or positional (at the index's arity) when
/// `base` is, and with the spec's level count (#116).
fn spec_header(spec: &IndexSpec, base: &RelationHeader) -> RelationHeader {
    let header = if base.attrs().is_empty() {
        RelationHeader::new_positional(&spec.relation, spec.columns.len())
    } else {
        let attrs = spec
            .columns
            .iter()
            .map(|&column| base.attrs()[column].clone())
            .collect();
        RelationHeader::new(&spec.relation, attrs)
    };
    header.with_levels(spec.levels)
}

/// The indexes of one prepared query, made by [`build`] or [`build_with`]: one
/// structure per [`IndexSpec`], in id order, and what the constant checks
/// decided.
///
/// The indexes hold copies of their rows and borrow nothing from the catalog,
/// so a benchmark can drop them after its timers stop.
pub struct Indexes<R> {
    /// The specs the indexes were built from, in id order.
    specs: Vec<IndexSpec>,
    /// `relations[id]` is index `#<id>`.
    relations: Vec<R>,
    multiplicity: usize,
    rows: usize,
}

impl<R> Indexes<R> {
    /// The index named `id` (`#0`, `#1`, …), if there is one. Only the exact
    /// spelling names an index.
    pub fn get(&self, id: &str) -> Option<&R> {
        let digits = id.strip_prefix(INDEX_ID_PREFIX)?;
        // `parse` alone would also take `#01` and `#+1`, which no id is spelled
        // as.
        let padded = digits.len() > 1 && digits.starts_with('0');
        if padded || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        self.relations.get(digits.parse::<usize>().ok()?)
    }

    /// Each index with the spec it was built from, in id order.
    pub fn iter(&self) -> impl Iterator<Item = (&IndexSpec, &R)> {
        self.specs.iter().zip(&self.relations)
    }

    /// How many times `execute` emits each answer: the product of the constant
    /// checks' counts, each clamped to 1 unless the structure keeps
    /// duplicates ([`Relation::KEEPS_DUPLICATES`]). Zero when a check
    /// admits no row.
    pub fn multiplicity(&self) -> usize { self.multiplicity }

    /// The rows the build copied: the sum of the index views' counts, taken
    /// when the query was prepared.
    pub fn rows(&self) -> usize { self.rows }
}

/// How many times `execute` emits each answer, decided by the constant checks
/// alone: 1 with no checks; 0 when any check's view counts no row; otherwise
/// the product of the checks' counts, each clamped to 1 unless
/// `keeps_duplicates` ([`Relation::KEEPS_DUPLICATES`]: a structure that keeps
/// duplicates answers once per row, one that does not answers once). It reads
/// the catalog only, so an engine that builds no [`Indexes`] applies the same
/// rule, and [`build_with`] calls it with its structure's flag.
///
/// # Panics
///
/// If `prepared` was made over another catalog and a relation a check reads
/// is missing.
pub fn check_multiplicity(catalog: &Catalog, prepared: &Prepared, keeps_duplicates: bool) -> usize {
    let mut multiplicity = 1usize;
    for check in &prepared.checks {
        let tuples = tuples_of(catalog, &check.relation);
        let count = TupleView::new(tuples, check.filter.clone(), Vec::new()).count();
        let copies = if keeps_duplicates {
            count
        } else {
            count.min(1)
        };
        multiplicity = multiplicity.saturating_mul(copies);
    }
    multiplicity
}

/// Builds the indexes of `prepared` from `catalog`, constructing each with
/// `construct`: the timed build.
///
/// Each spec becomes a [`TupleView`] over its relation's flat tuples, handed
/// with the index's header to `construct` (normally [`Relation::from_view`], as
/// [`build`] does; the binary's families pass their own to carry a config and a
/// build mode). Each constant check counts the rows its constants admit, and
/// the counts multiply into [`multiplicity`](Indexes::multiplicity).
///
/// # Panics
///
/// If `prepared` was made over another catalog and a relation it reads is
/// missing, or for another trie-level policy than `R`'s
/// ([`Prepared::trie_levels`], [`Relation::TRIE_LEVELS`]). In debug builds,
/// also if the catalog's rows changed since `prepare` counted them.
pub fn build_with<R: Relation>(
    catalog: &Catalog, prepared: &Prepared,
    mut construct: impl FnMut(RelationHeader, TupleView<'_>) -> R,
) -> Indexes<R> {
    // A query planned for one structure's levels must not be built as
    // another's: a `keys` trie given an `all` plan would build every level
    // under a `keys` label.
    assert_eq!(
        prepared.levels,
        R::TRIE_LEVELS,
        "a query prepared for {:?} trie levels cannot be built by a structure with {:?} trie \
         levels",
        prepared.levels,
        R::TRIE_LEVELS,
    );
    // A check keeps no column: it only counts the rows its filter admits.
    let multiplicity = check_multiplicity(catalog, prepared, R::KEEPS_DUPLICATES);

    let relations: Vec<R> = prepared
        .indexes
        .iter()
        .zip(&prepared.index_rows)
        .map(|(spec, &rows)| {
            let base = catalog.header(&spec.relation).expect(CATALOG_HOLDS);
            let view = spec.view(tuples_of(catalog, &spec.relation));
            debug_assert_eq!(view.count(), rows, "the catalog changed since `prepare`");
            construct(spec_header(spec, base), view)
        })
        .collect();

    Indexes {
        specs: prepared.indexes.clone(),
        relations,
        multiplicity,
        rows: prepared.index_rows.iter().sum(),
    }
}

/// [`build_with`] constructing each index with [`Relation::from_view`].
///
/// # Panics
///
/// As [`build_with`].
pub fn build<R: Relation>(catalog: &Catalog, prepared: &Prepared) -> Indexes<R> {
    build_with(catalog, prepared, R::from_view)
}

/// Joins `indexes` with `JA` and lends each answer's head to `emit`: the timed
/// join.
///
/// `JoinAlgo::join_for_each` runs over the indexes the executed query names,
/// and every row it produces is lent to `emit` as its first
/// [`head_len`](Prepared::head_len) values (bag semantics: nothing is
/// deduplicated). The head is emitted once per unit of
/// [`multiplicity`](Indexes::multiplicity), so a check that holds nowhere emits
/// nothing. When every atom was a check the executed query has no atom, and
/// the join's one answer, the empty row, is emitted `multiplicity` times
/// (validation makes the head empty then, since it binds every head variable
/// in an atom).
///
/// Nothing is collected here. A lazy `HashTrie` builds the children a join
/// reaches, through `&self`, so its heap size grows with each run: measure
/// `space` before joining.
///
/// # Panics
///
/// In debug builds, if `indexes` were not built from `prepared` (their specs
/// differ).
pub fn execute<R, JA>(prepared: &Prepared, indexes: &Indexes<R>, emit: impl FnMut(&[usize]))
where
    R: JoinIterable,
    JA: JoinAlgo<R>,
{
    execute_prefix::<R, JA>(prepared, indexes, prepared.head_len, emit);
}

/// [`execute`], lending every variable of the executed query instead of the
/// head: each row is [`assignment_width`](Prepared::assignment_width) values
/// in the executed query's canonical order (column `i` is
/// `canonical_names(prepared.query())[i]`, the head's variables first), the
/// order the executors emit. It slices no head, and applies
/// [`multiplicity`](Indexes::multiplicity) as `execute` does: a check that
/// holds nowhere emits nothing, and a query of checks emits the empty row
/// `multiplicity` times. Nothing is collected here; the `materialize` metric
/// pushes the rows into a `Tuples`.
///
/// # Panics
///
/// As [`execute`].
pub fn execute_assignments<R, JA>(
    prepared: &Prepared, indexes: &Indexes<R>, emit: impl FnMut(&[usize]),
) where
    R: JoinIterable,
    JA: JoinAlgo<R>,
{
    execute_prefix::<R, JA>(prepared, indexes, prepared.assignment_width(), emit);
}

/// The one body of [`execute`] and [`execute_assignments`]: the join, lending
/// the first `lent` values of each row, `multiplicity` times. The executors
/// emit every variable of the query they run in its canonical order
/// (`canonical_names(prepared.query())`), and `analyse` numbers the head's
/// variables `0..head_len` in head order, so the head is each row's prefix, and
/// the whole row is its first `assignment_width` values. Lending a prefix
/// allocates nothing.
#[inline]
fn execute_prefix<R, JA>(
    prepared: &Prepared, indexes: &Indexes<R>, lent: usize, mut emit: impl FnMut(&[usize]),
) where
    R: JoinIterable,
    JA: JoinAlgo<R>,
{
    debug_assert_eq!(
        indexes.specs, prepared.indexes,
        "the indexes were not built from this `Prepared`"
    );
    let multiplicity = indexes.multiplicity;
    if multiplicity == 0 {
        return;
    }
    JA::join_for_each(&prepared.executed, &indexes.relations, |row| {
        let lent_row = &row[..lent];
        for _ in 0..multiplicity {
            emit(lent_row);
        }
    });
}

/// Sorts `rows` (`Tuples::sort`, the sort both sorted tries build with) and
/// counts the adjacent-distinct rows, returning the sorted batch and the count.
/// The `materialize` metric of kermit's cells and of DuckDB both end here, so
/// the sort costs the same everywhere; the batch is returned so that the
/// caller frees it after its timer stops. Over the full assignments of
/// duplicate-free inputs nothing is removed by the count, and the sort is the
/// cost a deduplicating result trie pays.
pub fn materialize_count(mut rows: Tuples) -> (Tuples, u64) {
    rows.sort();
    let mut distinct = 0u64;
    let mut previous: Option<&[usize]> = None;
    for row in rows.rows() {
        if previous != Some(row) {
            distinct += 1;
        }
        previous = Some(row);
    }
    (rows, distinct)
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        kermit_algos::{
            analyse, BinaryHashJoin, CardinalityOptimiser, CostBasedJoinOrder, CostBasedOptimiser,
            DerivedJoinOrder, HashTriejoin, JoinOrder, JoinOrderOptimiser, JoinOrdering,
            LeapfrogTriejoin, LexicographicOptimiser, QueryOptimiser, RewriteError,
        },
        kermit_ds::{Cardinality, Filter, HashIndex, HashTrie, RelationHeader, TreeTrie},
        std::{cell::RefCell, rc::Rc},
    };

    /// A catalog of positional relations, each `(name, arity, rows)`, gathered
    /// at `level`.
    fn catalog_at(
        level: StatisticsLevel, relations: Vec<(&str, usize, Vec<Vec<usize>>)>,
    ) -> Catalog {
        let relations = relations
            .into_iter()
            .map(|(name, arity, rows)| {
                let mut tuples = Tuples::new(arity);
                for row in &rows {
                    tuples.push(row);
                }
                (RelationHeader::new_positional(name, arity), tuples)
            })
            .collect();
        Catalog::new(relations, level)
    }

    /// [`catalog_at`] at tuple counts, which is all the default optimiser
    /// reads.
    fn catalog(relations: Vec<(&str, usize, Vec<Vec<usize>>)>) -> Catalog {
        catalog_at(StatisticsLevel::TupleCounts, relations)
    }

    fn parse(text: &str) -> JoinQuery { text.parse().expect("a well-formed query") }

    /// A planner for `optimiser`.
    fn planner_of(optimiser: impl QueryOptimiser + 'static) -> Planner {
        Planner::new(Box::new(optimiser))
    }

    /// Plans in canonical variable order, so a test can read the plan off the
    /// query.
    fn lexicographic() -> Planner { planner_of(LexicographicOptimiser) }

    fn prepared_for(catalog: &Catalog, text: &str) -> Prepared {
        prepare(catalog, &parse(text), &lexicographic(), TrieLevels::All).expect("a valid query")
    }

    fn spec(relation: &str, filter: Filter, columns: Vec<usize>) -> IndexSpec {
        let levels = columns.len();
        IndexSpec {
            relation: relation.into(),
            filter,
            columns,
            levels,
        }
    }

    /// `plan_query` decides everything `prepare` does: the executed query, the
    /// index specs, the checks and the widths, under each level policy. Only
    /// the row counts are `prepare`'s own.
    #[test]
    fn plan_query_decides_what_prepare_does_and_counts_no_row() {
        let c = catalog(vec![
            ("p", 2, vec![vec![1, 10], vec![2, 20], vec![3, 10]]),
            ("q", 2, vec![vec![10, 7], vec![20, 8]]),
            ("s", 1, vec![vec![5]]),
        ]);
        let query = parse("Q(X, Z) :- p(X, Y), q(Y, Z), p(X, c10), s(c5).");
        for levels in [TrieLevels::All, TrieLevels::JoinKeys, TrieLevels::ProbeKeys] {
            let planned = plan_query(&c, &query, &lexicographic(), levels).expect("a valid query");
            let prepared = prepare(&c, &query, &lexicographic(), levels).expect("a valid query");
            assert_eq!(
                planned.executed.query().to_string(),
                prepared.query().to_string()
            );
            assert_eq!(
                planned.executed.plan().variable_ordering,
                prepared.plan().variable_ordering
            );
            assert_eq!(planned.indexes, prepared.indexes());
            assert_eq!(planned.checks.len(), prepared.checks().len());
            assert_eq!(planned.head_len, prepared.head_len());
            assert_eq!(planned.assignment_width, prepared.assignment_width());
            assert_eq!(planned.levels, prepared.trie_levels());
            // The filtered index admits two of `p`'s three rows.
            assert_eq!(prepared.index_rows().len(), prepared.indexes().len());
            assert!(prepared.index_rows().contains(&2));
        }
    }

    /// A query `prepare` refuses is refused by `plan_query`, with the same
    /// error.
    #[test]
    fn plan_query_refuses_what_prepare_refuses() {
        let c = catalog(vec![("p", 2, vec![vec![1, 10]])]);
        let query = parse("Q(X) :- missing(X).");
        let planned = plan_query(&c, &query, &lexicographic(), TrieLevels::All).unwrap_err();
        let prepared = prepare(&c, &query, &lexicographic(), TrieLevels::All).unwrap_err();
        assert_eq!(planned.to_string(), prepared.to_string());
    }

    #[test]
    fn a_constant_filters_the_index() {
        let c = catalog(vec![("p", 2, vec![vec![1, 10], vec![2, 20], vec![3, 30]])]);
        let prepared = prepared_for(&c, "Q(X) :- p(X, c10).");
        assert_eq!(prepared.indexes().to_vec(), vec![spec(
            "p",
            Filter::new(vec![(1, 10)], vec![]),
            vec![0]
        )]);
        assert!(prepared.checks().is_empty());
        assert_eq!(prepared.relations(), vec!["p"]);
        assert_eq!(prepared.head_len(), 1);
        assert_eq!(prepared.query().to_string(), "Q(X) :- #0(X).");
        assert_eq!(prepared.plan().variable_ordering, vec![0]);
    }

    #[test]
    fn a_repeated_variable_becomes_an_equality() {
        let c = catalog(vec![("r", 2, vec![
            vec![1, 1],
            vec![1, 2],
            vec![2, 3],
            vec![3, 3],
        ])]);
        let prepared = prepared_for(&c, "Q(X) :- r(X, X).");
        assert_eq!(prepared.indexes().to_vec(), vec![spec(
            "r",
            Filter::new(vec![], vec![(0, 1)]),
            vec![0]
        )]);
        assert_eq!(prepared.query().to_string(), "Q(X) :- #0(X).");
    }

    #[test]
    fn a_constant_and_a_repeat_share_one_filter() {
        let c = catalog(vec![("t", 3, vec![vec![1, 5, 1], vec![1, 5, 2], vec![
            2, 6, 2,
        ]])]);
        let prepared = prepared_for(&c, "Q(X) :- t(X, c5, X).");
        assert_eq!(prepared.indexes().to_vec(), vec![spec(
            "t",
            Filter::new(vec![(1, 5)], vec![(0, 2)]),
            vec![0]
        )]);
    }

    /// `r(X, X)` is a filtered read of `r` and `r(X, Y)` an unfiltered one: two
    /// indexes.
    #[test]
    fn mixed_occurrences_of_one_relation_get_two_indexes() {
        let c = catalog(vec![("r", 2, vec![
            vec![1, 1],
            vec![1, 2],
            vec![2, 3],
            vec![3, 3],
        ])]);
        let prepared = prepared_for(&c, "Q(X, Y) :- r(X, X), r(X, Y).");
        assert_eq!(prepared.indexes().to_vec(), vec![
            spec("r", Filter::new(vec![], vec![(0, 1)]), vec![0]),
            spec("r", Filter::none(), vec![0, 1]),
        ]);
        assert_eq!(prepared.query().to_string(), "Q(X, Y) :- #0(X), #1(X, Y).");
        assert_eq!(prepared.relations(), vec!["r"]);
    }

    /// A `_` is an unused named variable, so its column is kept. In the middle
    /// the plan binds `Z` before the placeholder's variable, so the index
    /// reads columns 0, 2, 1.
    #[test]
    fn a_placeholder_is_a_kept_column() {
        let c = catalog(vec![
            ("r", 2, vec![vec![1, 2]]),
            ("t", 3, vec![vec![1, 2, 3]]),
        ]);
        let trailing = prepared_for(&c, "Q(X) :- r(X, _).");
        assert_eq!(trailing.indexes().to_vec(), vec![spec(
            "r",
            Filter::none(),
            vec![0, 1]
        )]);
        let middle = prepared_for(&c, "Q(X, Z) :- t(X, _, Z).");
        assert_eq!(middle.indexes().to_vec(), vec![spec(
            "t",
            Filter::none(),
            vec![0, 2, 1]
        )]);
        assert_eq!(middle.head_len(), 2);
    }

    /// Three reads of `e`, all in the same column order: one index, read three
    /// times.
    #[test]
    fn a_self_join_reads_one_merged_index() {
        let c = catalog(vec![("e", 2, vec![vec![1, 2], vec![2, 3], vec![1, 3]])]);
        let prepared = prepared_for(&c, "Q(X, Y, Z) :- e(X, Y), e(Y, Z), e(X, Z).");
        assert_eq!(prepared.indexes().to_vec(), vec![spec(
            "e",
            Filter::none(),
            vec![0, 1]
        )]);
        assert_eq!(
            prepared.query().to_string(),
            "Q(X, Y, Z) :- #0(X, Y), #0(Y, Z), #0(X, Z)."
        );
        assert_eq!(prepared.relations(), vec!["e"]);
        assert_eq!(prepared.plan().validate(&analyse(prepared.query())), Ok(()));
    }

    /// Reading a relation against its stored column order needs no copy
    /// protocol: the index is simply built reversed, and `edge(X, Y),
    /// edge(Y, X)` gets two.
    #[test]
    fn a_reversed_atom_gets_its_own_index() {
        let c = catalog(vec![("edge", 2, vec![vec![1, 2], vec![3, 4]])]);
        let reversed = prepared_for(&c, "Q(X, Y) :- edge(Y, X).");
        assert_eq!(reversed.indexes().to_vec(), vec![spec(
            "edge",
            Filter::none(),
            vec![1, 0]
        )]);
        assert_eq!(reversed.query().to_string(), "Q(X, Y) :- #0(X, Y).");

        let cycle = prepared_for(&c, "Q(X, Y) :- edge(X, Y), edge(Y, X).");
        assert_eq!(cycle.indexes().to_vec(), vec![
            spec("edge", Filter::none(), vec![0, 1]),
            spec("edge", Filter::none(), vec![1, 0]),
        ]);
        assert_eq!(cycle.query().to_string(), "Q(X, Y) :- #0(X, Y), #1(X, Y).");
    }

    /// An atom with no variable needs no index: it is a check, and its relation
    /// is still read.
    #[test]
    fn all_constant_atoms_become_checks() {
        let c = catalog(vec![
            ("r", 1, vec![vec![1], vec![2]]),
            ("s", 2, vec![vec![7, 8], vec![9, 9]]),
        ]);
        let prepared = prepared_for(&c, "Q(X) :- r(X), s(c7, c8).");
        assert_eq!(prepared.indexes().to_vec(), vec![spec(
            "r",
            Filter::none(),
            vec![0]
        )]);
        assert_eq!(prepared.checks().to_vec(), vec![Access {
            relation: "s".into(),
            filter: Filter::new(vec![(0, 7), (1, 8)], vec![]),
            columns: vec![],
            variables: vec![],
        }]);
        assert_eq!(prepared.relations(), vec!["r", "s"]);
        assert_eq!(prepared.query().to_string(), "Q(X) :- #0(X).");
        assert_eq!(prepared.head_len(), 1);
    }

    /// The answer is named after the head predicate, with the head's
    /// variables as its attributes in head order, also when the head reorders
    /// the body's variables; its arity is the head's length.
    #[test]
    fn the_answer_header_names_the_head() {
        let c = catalog(vec![("p", 2, vec![vec![1, 10]])]);
        let prepared = prepared_for(&c, "Answer(Y, X) :- p(X, Y).");
        let header = prepared.answer_header();
        assert_eq!(header.name(), "Answer");
        assert_eq!(header.attrs().to_vec(), vec!["Y", "X"]);
        assert_eq!(header.arity(), prepared.head_len());
    }

    /// An empty head names an answer with no attributes. The parser cannot
    /// write an empty head, so the query is built by clearing one.
    #[test]
    fn an_empty_head_names_an_answer_of_arity_zero() {
        let c = catalog(vec![("s", 2, vec![vec![7, 8]])]);
        let mut query = parse("Q(X) :- s(c7, c8).");
        query.head.terms.clear();
        let header = prepare(&c, &query, &lexicographic(), TrieLevels::All)
            .expect("a query of checks")
            .answer_header();
        assert_eq!((header.name(), header.arity()), ("Q", 0));
        assert!(header.attrs().is_empty());
    }

    #[test]
    fn a_malformed_query_is_refused_with_validations_error() {
        let c = catalog(vec![("edge", 2, vec![vec![1, 2]])]);
        let refused =
            |text: &str| prepare(&c, &parse(text), &lexicographic(), TrieLevels::All).unwrap_err();
        assert_eq!(refused("Q(X) :- missing(X)."), JoinError::UnknownRelation {
            relation: "missing".into(),
            known: vec!["edge".into()],
        });
        assert_eq!(refused("Q(X) :- edge(X)."), JoinError::ArityMismatch {
            atom: "edge(X)".into(),
            relation: "edge".into(),
            terms: 1,
            arity: 2,
        });
        assert_eq!(
            refused("Q(X) :- edge(X, cfoo)."),
            JoinError::MalformedConstant(RewriteError::BadAtom("cfoo".into()))
        );
        assert_eq!(
            refused("Q(Z) :- edge(X, Y)."),
            JoinError::UnboundHeadVariable {
                variable: "Z".into(),
            }
        );
    }

    /// Plans like `lexicographic` but declares that it reads per-column
    /// distinct counts.
    struct NeedsColumns;

    impl QueryOptimiser for NeedsColumns {
        fn plan(&self, query: &JoinQuery, stats: &CatalogStats) -> QueryPlan {
            LexicographicOptimiser.plan(query, stats)
        }

        fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::ColumnDistinct }
    }

    /// A query that fails validation reports that error, not
    /// `MissingStatistics`: the statistics check runs after validation.
    #[test]
    fn validation_errors_win_over_missing_statistics() {
        let c = catalog(vec![("edge", 2, vec![vec![1, 2]])]);
        let refused = prepare(
            &c,
            &parse("Q(X) :- missing(X)."),
            &planner_of(NeedsColumns),
            TrieLevels::All,
        );
        assert_eq!(refused.unwrap_err(), JoinError::UnknownRelation {
            relation: "missing".into(),
            known: vec!["edge".into()],
        });
    }

    /// An optimiser that reads more than the catalog gathered is refused, and
    /// the same relations gathered at its level are prepared.
    #[test]
    fn an_optimiser_reading_ungathered_statistics_is_refused() {
        let relations = || {
            vec![
                ("first", 1, vec![vec![1], vec![2], vec![3]]),
                ("second", 1, vec![vec![2], vec![3], vec![4]]),
            ]
        };
        let query = parse("Q(X) :- first(X), second(X).");
        let planner = planner_of(NeedsColumns);
        let refused = prepare(&catalog(relations()), &query, &planner, TrieLevels::All);
        assert_eq!(refused.unwrap_err(), JoinError::MissingStatistics {
            required: StatisticsLevel::ColumnDistinct,
            available: StatisticsLevel::TupleCounts,
        });
        let analysed = catalog_at(StatisticsLevel::ColumnDistinct, relations());
        assert!(prepare(&analysed, &query, &planner, TrieLevels::All).is_ok());
    }

    /// Plans like `lexicographic`, records the query and statistics it is
    /// handed, and declares that it reads `level`. Clones share the record,
    /// so a test keeps one while the planner owns the other.
    #[derive(Clone)]
    struct StatsSpy {
        level: StatisticsLevel,
        seen: Rc<RefCell<Option<(JoinQuery, CatalogStats)>>>,
    }

    impl StatsSpy {
        fn new(level: StatisticsLevel) -> Self {
            StatsSpy {
                level,
                seen: Rc::default(),
            }
        }

        /// What the optimiser was handed by the last `prepare`.
        fn taken(&self) -> (JoinQuery, CatalogStats) {
            self.seen
                .borrow_mut()
                .take()
                .expect("the optimiser planned")
        }
    }

    impl QueryOptimiser for StatsSpy {
        fn plan(&self, query: &JoinQuery, stats: &CatalogStats) -> QueryPlan {
            *self.seen.borrow_mut() = Some((query.clone(), stats.clone()));
            LexicographicOptimiser.plan(query, stats)
        }

        fn required_statistics(&self) -> StatisticsLevel { self.level }
    }

    /// Three relations for [`STATISTICS_QUERY`]. `r` has two diagonal rows, `s`
    /// has three rows with 5 in its second column, and `u` is read whole.
    fn statistics_relations() -> Vec<(&'static str, usize, Vec<Vec<usize>>)> {
        vec![
            ("r", 2, vec![vec![1, 1], vec![1, 2], vec![2, 3], vec![3, 3]]),
            ("s", 3, vec![
                vec![1, 5, 7],
                vec![1, 5, 8],
                vec![3, 5, 9],
                vec![3, 6, 7],
                vec![4, 6, 6],
            ]),
            ("u", 2, vec![vec![1, 2], vec![1, 3], vec![2, 3], vec![2, 4]]),
        ]
    }

    const STATISTICS_QUERY: &str = "Q(X, Y) :- r(X, X), s(X, c5, W), u(X, Y).";

    /// The planner plans the query of accesses and reads statistics keyed by
    /// access id: a filtered access is counted through its filter, an
    /// unfiltered one is its relation's.
    #[test]
    fn the_planner_reads_statistics_of_the_accesses() {
        let c = catalog_at(StatisticsLevel::ColumnDistinct, statistics_relations());
        let spy = StatsSpy::new(StatisticsLevel::ColumnDistinct);
        prepare(
            &c,
            &parse(STATISTICS_QUERY),
            &planner_of(spy.clone()),
            TrieLevels::All,
        )
        .unwrap();
        let (planned, stats) = spy.taken();

        assert_eq!(planned.to_string(), "Q(X, Y) :- @0(X), @1(X, W), @2(X, Y).");
        // r(X, X): the rows (1, 1) and (3, 3), kept column 0.
        assert_eq!(stats.tuples("@0"), Some(2));
        assert_eq!(stats.distinct("@0", 0), Some(2));
        // s(X, c5, W): the rows (1, 5, 7), (1, 5, 8) and (3, 5, 9), kept
        // columns 0 and 2.
        assert_eq!(stats.tuples("@1"), Some(3));
        assert_eq!(
            (stats.distinct("@1", 0), stats.distinct("@1", 1)),
            (Some(2), Some(3))
        );
        // u(X, Y): unfiltered, so the catalog's own statistics.
        assert_eq!(stats.tuples("@2"), Some(4));
        assert_eq!(
            (stats.distinct("@2", 0), stats.distinct("@2", 1)),
            (Some(2), Some(3))
        );
        // Nothing is keyed by the relations' own names.
        assert_eq!(stats.tuples("r"), None);
    }

    /// An optimiser that reads only tuple counts gets exact counts of the
    /// filtered accesses and no distinct counts, so no filtered scan pays
    /// for what nobody reads.
    #[test]
    fn a_planner_reading_only_counts_gets_counts_of_filtered_accesses() {
        let c = catalog(statistics_relations());
        let spy = StatsSpy::new(StatisticsLevel::TupleCounts);
        prepare(
            &c,
            &parse(STATISTICS_QUERY),
            &planner_of(spy.clone()),
            TrieLevels::All,
        )
        .unwrap();
        let (_, stats) = spy.taken();
        let counts = (stats.tuples("@0"), stats.tuples("@1"), stats.tuples("@2"));
        assert_eq!(counts, (Some(2), Some(3), Some(4)));
        for id in ["@0", "@1", "@2"] {
            assert_eq!(stats.distinct(id, 0), None, "{id}");
        }
    }

    /// The distinct-value scan of a filtered access is gated on what the
    /// planner reads, not on what the catalog gathered: over a catalog
    /// gathered at `ColumnDistinct`, a planner that reads only counts still
    /// gets exact counts of the filtered accesses and no distinct counts, so
    /// the scan is not paid for. (An unfiltered access is its relation's
    /// catalog entry whatever the planner reads, so only the filtered
    /// accesses `@0` and `@1` are checked.)
    #[test]
    fn a_planner_reading_only_counts_skips_the_distinct_scan_of_a_richer_catalog() {
        let c = catalog_at(StatisticsLevel::ColumnDistinct, statistics_relations());
        let spy = StatsSpy::new(StatisticsLevel::TupleCounts);
        prepare(
            &c,
            &parse(STATISTICS_QUERY),
            &planner_of(spy.clone()),
            TrieLevels::All,
        )
        .unwrap();
        let (_, stats) = spy.taken();
        assert_eq!((stats.tuples("@0"), stats.tuples("@1")), (Some(2), Some(3)));
        for id in ["@0", "@1"] {
            assert_eq!(stats.distinct(id, 0), None, "{id}");
        }
    }

    /// How many tuples each index of `indexes` stores, in id order.
    fn stored<R: Cardinality>(indexes: &Indexes<R>) -> Vec<usize> {
        indexes
            .iter()
            .map(|(_, index)| index.tuple_count())
            .collect()
    }

    /// Each index is its relation read through the spec's filter and columns:
    /// `r`'s diagonal (1, 1) and (3, 3); `s(X, c5, W)`'s (1, 7), (1, 8) and
    /// (3, 9); all four rows of `u`.
    #[test]
    fn build_copies_each_index_through_its_filter_and_columns() {
        let c = catalog(statistics_relations());
        let prepared = prepared_for(&c, STATISTICS_QUERY);

        let sorted = build::<TreeTrie>(&c, &prepared);
        let relations: Vec<&str> = sorted
            .iter()
            .map(|(spec, _)| spec.relation.as_str())
            .collect();
        assert_eq!(relations, vec!["r", "s", "u"]);
        assert_eq!(stored(&sorted), vec![2, 3, 4]);
        assert_eq!(sorted.rows(), 9);
        assert_eq!(sorted.multiplicity(), 1);

        let hashed = build::<HashTrie>(&c, &prepared);
        assert_eq!(stored(&hashed), vec![2, 3, 4]);
        assert_eq!(hashed.rows(), 9);
    }

    /// The constructor gets the index's header (named for the relation,
    /// attributes in index order) and the view that `IndexSpec` describes.
    #[test]
    fn build_with_hands_the_constructor_each_header_and_view() {
        let mut tuples = Tuples::new(2);
        tuples.push(&[1, 2]);
        tuples.push(&[3, 4]);
        let header = RelationHeader::new("edge", vec!["src".into(), "dst".into()]);
        let c = Catalog::new(vec![(header, tuples)], StatisticsLevel::TupleCounts);
        let prepared = prepared_for(&c, "Q(X, Y) :- edge(Y, X).");

        let mut seen = Vec::new();
        let indexes: Indexes<TreeTrie> = build_with(&c, &prepared, |header, view| {
            seen.push((header.clone(), view.columns().to_vec(), view.count()));
            <TreeTrie as Relation>::from_view(header, view)
        });

        let reversed = RelationHeader::new("edge", vec!["dst".into(), "src".into()]);
        assert_eq!(seen, vec![(reversed, vec![1, 0], 2)]);
        assert_eq!(indexes.rows(), 2);
    }

    /// The header keeps the relation's name and takes the attributes at the
    /// spec's columns; a positional header stays positional, at the index's
    /// arity.
    #[test]
    fn an_index_header_follows_the_spec_columns() {
        let index = spec("edge", Filter::none(), vec![1]);
        let named = RelationHeader::new("edge", vec!["src".into(), "dst".into()]);
        assert_eq!(
            spec_header(&index, &named),
            RelationHeader::new("edge", vec!["dst".into()])
        );
        let positional = RelationHeader::new_positional("edge", 2);
        assert_eq!(
            spec_header(&index, &positional),
            RelationHeader::new_positional("edge", 1)
        );
    }

    /// Only the spelling `#<k>` names index `k`.
    #[test]
    fn an_index_is_found_only_by_its_exact_id() {
        let c = catalog(vec![("p", 1, vec![vec![1]])]);
        let indexes = build::<TreeTrie>(&c, &prepared_for(&c, "Q(X) :- p(X)."));
        assert!(indexes.get("#0").is_some());
        for id in ["#1", "#00", "#+0", "#", "@0", "0", "#18446744073709551616"] {
            assert!(indexes.get(id).is_none(), "{id}");
        }
    }

    /// An all-constant atom counts the rows its constants admit. Hash tries
    /// keep duplicates, so they multiply by the count; the sorted tries do
    /// not, so they clamp it to one. A count of zero empties the product on
    /// both.
    #[test]
    fn checks_multiply_on_hash_tries_only() {
        let c = catalog(vec![
            ("r", 1, vec![vec![1], vec![2]]),
            ("s", 2, vec![vec![7, 8], vec![7, 8], vec![9, 9]]),
            ("t", 1, vec![vec![5], vec![5], vec![5]]),
        ]);
        let multiplicity = |text: &str| {
            let prepared = prepared_for(&c, text);
            (
                build::<TreeTrie>(&c, &prepared).multiplicity(),
                build::<HashTrie>(&c, &prepared).multiplicity(),
            )
        };
        assert_eq!(multiplicity("Q(X) :- r(X)."), (1, 1));
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8)."), (1, 2));
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8), t(c5)."), (1, 6));
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8), s(c7, c9)."), (0, 0));
    }

    #[test]
    fn an_empty_relation_builds_an_empty_index() {
        let c = catalog(vec![("e", 2, vec![])]);
        let indexes = build::<TreeTrie>(&c, &prepared_for(&c, "Q(X) :- e(X, Y)."));
        assert_eq!(indexes.rows(), 0);
        assert_eq!(stored(&indexes), vec![0]);
    }

    /// `query` prepared over `catalog` by `planner`, built as `R` and joined by
    /// `JA`, with the rows sorted.
    fn join_with<R: Relation, JA: JoinAlgo<R>>(
        catalog: &Catalog, query: &JoinQuery, planner: &Planner,
    ) -> Vec<Vec<usize>> {
        let prepared = prepare(catalog, query, planner, R::TRIE_LEVELS).expect("a valid query");
        let indexes = build::<R>(catalog, &prepared);
        let mut rows = Vec::new();
        execute::<R, JA>(&prepared, &indexes, |row| rows.push(row.to_vec()));
        rows.sort();
        rows
    }

    /// The sorted answer of `text` (`TreeTrie` under `LeapfrogTriejoin`), then
    /// its hash answer (`HashTrie` under `HashTriejoin`), both planned in
    /// canonical order.
    fn answers(catalog: &Catalog, text: &str) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
        let query = parse(text);
        (
            join_with::<TreeTrie, LeapfrogTriejoin>(catalog, &query, &lexicographic()),
            join_with::<HashTrie, HashTriejoin>(catalog, &query, &lexicographic()),
        )
    }

    /// Asserts that both families answer `text` with `expected`.
    fn assert_answers(catalog: &Catalog, text: &str, expected: Vec<Vec<usize>>) {
        let (sorted, hashed) = answers(catalog, text);
        assert_eq!(sorted, expected, "TreeTrie, LeapfrogTriejoin: {text}");
        assert_eq!(hashed, expected, "HashTrie, HashTriejoin: {text}");
    }

    #[test]
    fn constants_and_repeats_filter_the_answer() {
        let c = catalog(vec![
            ("p", 2, vec![vec![1, 10], vec![2, 20], vec![3, 30]]),
            ("r", 2, vec![
                vec![1, 1],
                vec![1, 2],
                vec![2, 3],
                vec![3, 3],
                vec![4, 5],
            ]),
            ("t", 3, vec![
                vec![1, 5, 1],
                vec![1, 5, 2],
                vec![2, 6, 2],
                vec![3, 5, 3],
            ]),
        ]);
        // A constant keeps the rows that hold it.
        assert_answers(&c, "Q(X) :- p(X, c10).", vec![vec![1]]);
        // A repeated variable keeps the diagonal.
        assert_answers(&c, "Q(X) :- r(X, X).", vec![vec![1], vec![3]]);
        // Both on one atom: column 1 is 5 and column 0 equals column 2.
        assert_answers(&c, "Q(X) :- t(X, c5, X).", vec![vec![1], vec![3]]);
        // Two reads of one relation: the diagonal joined with the whole
        // relation.
        assert_answers(&c, "Q(X, Y) :- r(X, X), r(X, Y).", vec![
            vec![1, 1],
            vec![1, 2],
            vec![3, 3],
        ]);
    }

    /// `_` is an unused variable, so `X` repeats once per row (bag semantics),
    /// and a named variable missing from the head is not in the output.
    #[test]
    fn placeholders_keep_bag_semantics_and_the_head_projects() {
        let c = catalog(vec![
            ("r", 2, vec![vec![1, 2], vec![1, 3], vec![2, 4]]),
            ("t", 3, vec![vec![1, 2, 3], vec![1, 4, 3], vec![2, 5, 6]]),
        ]);
        assert_answers(&c, "Q(X) :- r(X, _).", vec![vec![1], vec![1], vec![2]]);
        assert_answers(&c, "Q(X, Z) :- t(X, _, Z).", vec![
            vec![1, 3],
            vec![1, 3],
            vec![2, 6],
        ]);
        assert_answers(&c, "Q(X) :- r(X, Y).", vec![vec![1], vec![1], vec![2]]);
    }

    /// The three atoms read one merged index.
    #[test]
    fn a_self_join_reads_one_index_for_every_atom() {
        let edges = vec![vec![1, 2], vec![2, 3], vec![1, 3], vec![3, 4], vec![2, 4]];
        let c = catalog(vec![("e", 2, edges)]);
        assert_answers(&c, "Q(X, Y, Z) :- e(X, Y), e(Y, Z), e(X, Z).", vec![
            vec![1, 2, 3],
            vec![2, 3, 4],
        ]);
    }

    /// An atom against the stored column order, and the two-cycle `stored`
    /// refused, run over reversed indexes.
    #[test]
    fn a_reversed_atom_joins_through_its_own_index() {
        let c = catalog(vec![("edge", 2, vec![vec![1, 2], vec![3, 4]])]);
        assert_answers(&c, "Q(X, Y) :- edge(Y, X).", vec![vec![2, 1], vec![4, 3]]);

        let c = catalog(vec![("edge", 2, vec![vec![1, 2], vec![2, 1], vec![2, 3]])]);
        assert_answers(&c, "Q(X, Y) :- edge(X, Y), edge(Y, X).", vec![
            vec![1, 2],
            vec![2, 1],
        ]);
    }

    /// `s(c7, c8)` holds twice and `t(c5)` three times: hash tries answer six
    /// times over, sorted tries once. A check that holds nowhere leaves no
    /// answer on either.
    #[test]
    fn all_constant_atoms_multiply_the_answer_on_hash_tries_only() {
        let c = catalog(vec![
            ("r", 1, vec![vec![1], vec![2]]),
            ("s", 2, vec![vec![7, 8], vec![7, 8], vec![9, 9]]),
            ("t", 1, vec![vec![5], vec![5], vec![5]]),
        ]);
        let (sorted, hashed) = answers(&c, "Q(X) :- r(X), s(c7, c8), t(c5).");
        assert_eq!(sorted, vec![vec![1], vec![2]]);
        let mut copies = vec![vec![1]; 6];
        copies.extend(vec![vec![2]; 6]);
        assert_eq!(hashed, copies);

        assert_answers(&c, "Q(X) :- r(X), s(c7, c9).", vec![]);
    }

    /// When every atom is a check there is nothing to join: the empty head row
    /// is emitted once per unit of multiplicity. The parser cannot write an
    /// empty head, so the query is built by clearing one.
    #[test]
    fn a_query_with_no_atom_left_emits_the_empty_head_per_unit_of_multiplicity() {
        let c = catalog(vec![("s", 2, vec![vec![7, 8], vec![7, 8], vec![9, 9]])]);
        let mut query = parse("Q(X) :- s(c7, c8).");
        query.head.terms.clear();
        assert!(prepare(&c, &query, &lexicographic(), TrieLevels::All)
            .unwrap()
            .query()
            .body
            .is_empty());

        let sorted = join_with::<TreeTrie, LeapfrogTriejoin>(&c, &query, &lexicographic());
        assert_eq!(sorted, vec![Vec::<usize>::new()]);
        let hashed = join_with::<HashTrie, HashTriejoin>(&c, &query, &lexicographic());
        assert_eq!(hashed, vec![Vec::<usize>::new(); 2]);

        let mut absent = parse("Q(X) :- s(c7, c9).");
        absent.head.terms.clear();
        assert!(join_with::<HashTrie, HashTriejoin>(&c, &absent, &lexicographic()).is_empty());
    }

    /// The sorted full assignments of `query` (planned in canonical order) as
    /// `R` through `JA`, each row `assignment_width` values wide.
    fn assignments_with<R: Relation, JA: JoinAlgo<R>>(
        catalog: &Catalog, query: &JoinQuery,
    ) -> Vec<Vec<usize>> {
        let prepared =
            prepare(catalog, query, &lexicographic(), R::TRIE_LEVELS).expect("a valid query");
        let indexes = build::<R>(catalog, &prepared);
        let mut rows = Vec::new();
        execute_assignments::<R, JA>(&prepared, &indexes, |row| {
            assert_eq!(row.len(), prepared.assignment_width());
            rows.push(row.to_vec());
        });
        rows.sort();
        rows
    }

    /// A head of `X` leaves `Y` (named, or a rewritten `_`) out of `execute`'s
    /// rows; `execute_assignments` lends it, after the head's variables.
    #[test]
    fn execute_assignments_lends_every_variable_where_execute_lends_the_head() {
        let c = catalog(vec![("r", 2, vec![vec![1, 2], vec![1, 3], vec![2, 4]])]);
        let want = vec![vec![1, 2], vec![1, 3], vec![2, 4]];
        for text in [
            "Q(X) :- r(X, Y).",
            "Q(X) :- r(X, _).",
            "Q(X, Y) :- r(X, Y).",
        ] {
            let query = parse(text);
            assert_eq!(prepared_for(&c, text).assignment_width(), 2, "{text}");
            assert_eq!(
                assignments_with::<TreeTrie, LeapfrogTriejoin>(&c, &query),
                want,
                "{text}"
            );
            assert_eq!(
                assignments_with::<HashTrie, HashTriejoin>(&c, &query),
                want,
                "{text}"
            );
            assert_eq!(
                assignments_with::<HashIndex, BinaryHashJoin>(&c, &query),
                want,
                "{text}"
            );
        }
        // `execute` still lends the head alone.
        let narrow = "Q(X) :- r(X, Y).";
        assert_eq!(prepared_for(&c, narrow).head_len(), 1);
        assert_eq!(
            join_with::<TreeTrie, LeapfrogTriejoin>(&c, &parse(narrow), &lexicographic()),
            vec![vec![1], vec![1], vec![2]]
        );
    }

    #[test]
    fn the_assignment_width_is_the_executed_querys_variable_count() {
        let c = catalog(vec![("r", 2, vec![vec![1, 2]]), ("s", 2, vec![vec![2, 3]])]);
        assert_eq!(
            prepared_for(&c, "Q(X) :- r(X, Y), s(Y, Z).").assignment_width(),
            3
        );
        assert_eq!(
            prepared_for(&c, "Q(X, Y, Z) :- r(X, Y), s(Y, Z).").assignment_width(),
            3
        );
        // A constant is no variable, and a repeated variable counts once.
        assert_eq!(
            prepared_for(&c, "Q(X) :- r(X, X), s(c2, c3).").assignment_width(),
            1
        );
    }

    /// Multiplicity applies to assignments as to head rows: hash tries answer
    /// once per copy of an all-constant atom's row, sorted tries once, and a
    /// check that holds nowhere leaves nothing.
    #[test]
    fn execute_assignments_applies_the_multiplicity_of_the_checks() {
        let c = catalog(vec![
            ("r", 2, vec![vec![1, 2], vec![2, 3]]),
            ("s", 2, vec![vec![7, 8], vec![7, 8], vec![9, 9]]),
        ]);
        let query = parse("Q(X) :- r(X, Y), s(c7, c8).");
        assert_eq!(
            assignments_with::<TreeTrie, LeapfrogTriejoin>(&c, &query),
            vec![vec![1, 2], vec![2, 3]]
        );
        assert_eq!(
            assignments_with::<HashTrie, HashTriejoin>(&c, &query),
            vec![vec![1, 2], vec![1, 2], vec![2, 3], vec![2, 3]]
        );
        assert_eq!(
            assignments_with::<HashIndex, BinaryHashJoin>(&c, &query),
            vec![vec![1, 2], vec![1, 2], vec![2, 3], vec![2, 3]]
        );
        let absent = parse("Q(X) :- r(X, Y), s(c7, c9).");
        assert!(assignments_with::<TreeTrie, LeapfrogTriejoin>(&c, &absent).is_empty());
        assert!(assignments_with::<HashTrie, HashTriejoin>(&c, &absent).is_empty());
        assert!(assignments_with::<HashIndex, BinaryHashJoin>(&c, &absent).is_empty());
    }

    /// When every atom is a check there is no variable to lend: the empty row
    /// is emitted once per unit of multiplicity.
    #[test]
    fn execute_assignments_of_a_query_of_checks_emits_the_empty_row_per_multiplicity() {
        let c = catalog(vec![("s", 2, vec![vec![7, 8], vec![7, 8], vec![9, 9]])]);
        let mut query = parse("Q(X) :- s(c7, c8).");
        query.head.terms.clear();
        let prepared =
            prepare(&c, &query, &lexicographic(), TrieLevels::All).expect("a valid query");
        assert_eq!(prepared.assignment_width(), 0);
        assert_eq!(
            assignments_with::<TreeTrie, LeapfrogTriejoin>(&c, &query),
            vec![Vec::<usize>::new()]
        );
        assert_eq!(
            assignments_with::<HashTrie, HashTriejoin>(&c, &query),
            vec![Vec::<usize>::new(); 2]
        );
        assert_eq!(
            assignments_with::<HashIndex, BinaryHashJoin>(&c, &query),
            vec![Vec::<usize>::new(); 2]
        );
    }

    /// The factored rule is the one `build_with` applied inline: one unit per
    /// check unless the structure keeps duplicates, then the check's own
    /// count, and zero when a check admits no row.
    #[test]
    fn check_multiplicity_is_the_rule_the_build_applies() {
        let c = catalog(vec![
            ("r", 1, vec![vec![1], vec![2]]),
            ("s", 2, vec![vec![7, 8], vec![7, 8], vec![9, 9]]),
            ("t", 1, vec![vec![5], vec![5], vec![5]]),
        ]);
        let multiplicity = |text: &str, keeps_duplicates: bool| {
            check_multiplicity(&c, &prepared_for(&c, text), keeps_duplicates)
        };
        assert_eq!(multiplicity("Q(X) :- r(X).", false), 1);
        assert_eq!(multiplicity("Q(X) :- r(X).", true), 1);
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8).", false), 1);
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8).", true), 2);
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8), t(c5).", false), 1);
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8), t(c5).", true), 6);
        let nowhere = "Q(X) :- r(X), s(c7, c8), s(c7, c9).";
        assert_eq!(multiplicity(nowhere, false), 0);
        assert_eq!(multiplicity(nowhere, true), 0);

        // `build` still takes it, per structure.
        let prepared = prepared_for(&c, "Q(X) :- r(X), s(c7, c8), t(c5).");
        assert_eq!(
            build::<TreeTrie>(&c, &prepared).multiplicity(),
            check_multiplicity(&c, &prepared, <TreeTrie as Relation>::KEEPS_DUPLICATES)
        );
        assert_eq!(
            build::<HashTrie>(&c, &prepared).multiplicity(),
            check_multiplicity(&c, &prepared, <HashTrie as Relation>::KEEPS_DUPLICATES)
        );
    }

    /// A batch of `arity`-ary rows.
    fn rows_of(arity: usize, rows: &[&[usize]]) -> Tuples {
        let mut batch = Tuples::new(arity);
        for row in rows {
            batch.push(row);
        }
        batch
    }

    #[test]
    fn materialize_count_sorts_the_rows_and_counts_the_distinct_ones() {
        let (sorted, distinct) =
            materialize_count(rows_of(2, &[&[2, 1], &[1, 2], &[2, 1], &[1, 1]]));
        assert_eq!(sorted.to_vecs(), vec![
            vec![1, 1],
            vec![1, 2],
            vec![2, 1],
            vec![2, 1]
        ]);
        assert_eq!(distinct, 3, "the duplicate row counts once");
    }

    #[test]
    fn materialize_count_of_no_rows_is_zero_and_keeps_the_arity() {
        let (sorted, distinct) = materialize_count(Tuples::new(3));
        assert_eq!((sorted.len(), sorted.arity(), distinct), (0, 3, 0));
    }

    /// Arity 0 has nothing to order, and every row is the empty row.
    #[test]
    fn materialize_count_of_empty_rows_is_one() {
        let (sorted, distinct) = materialize_count(rows_of(0, &[&[], &[], &[]]));
        assert_eq!((sorted.len(), distinct), (3, 1));
    }

    /// Rows wider than four sort by a permutation of row ids, not as arrays.
    #[test]
    fn materialize_count_sorts_wide_rows() {
        let (sorted, distinct) =
            materialize_count(rows_of(5, &[&[1, 2, 3, 4, 5], &[0, 9, 9, 9, 9], &[
                1, 2, 3, 4, 5,
            ]]));
        assert_eq!(sorted.to_vecs(), vec![
            vec![0, 9, 9, 9, 9],
            vec![1, 2, 3, 4, 5],
            vec![1, 2, 3, 4, 5]
        ]);
        assert_eq!(distinct, 2);
    }

    #[test]
    fn an_empty_relation_joins_to_nothing() {
        let c = catalog(vec![
            ("first", 1, vec![vec![1], vec![2]]),
            ("nothing", 1, vec![]),
        ]);
        assert_answers(&c, "Q(X) :- first(X), nothing(X).", vec![]);
    }

    /// Every optimiser plans the query of accesses, and the plan does not
    /// change the answer.
    #[test]
    fn every_optimiser_plans_over_the_accesses() {
        let c = catalog_at(StatisticsLevel::ColumnDistinct, statistics_relations());
        let query = parse(STATISTICS_QUERY);
        let expected = vec![vec![1, 2], vec![1, 2], vec![1, 3], vec![1, 3]];
        let planners = [
            planner_of(LexicographicOptimiser),
            planner_of(CardinalityOptimiser),
            planner_of(CostBasedOptimiser::default()),
        ];
        for planner in &planners {
            let sorted = join_with::<TreeTrie, LeapfrogTriejoin>(&c, &query, planner);
            assert_eq!(sorted, expected, "{planner:?}");
            let hashed = join_with::<HashTrie, HashTriejoin>(&c, &query, planner);
            assert_eq!(hashed, expected, "{planner:?}");
        }
    }

    /// Ids alone cannot tell two `Prepared` apart, since each numbers its
    /// indexes from `#0`, so `execute` compares the specs, in debug builds.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "were not built from this `Prepared`")]
    fn indexes_from_another_prepared_are_refused() {
        let c = catalog(vec![("p", 2, vec![vec![1, 10], vec![2, 20]])]);
        let first = prepared_for(&c, "Q(X) :- p(X, c10).");
        let second = prepared_for(&c, "Q(X) :- p(X, c20).");
        let indexes = build::<TreeTrie>(&c, &first);
        execute::<TreeTrie, LeapfrogTriejoin>(&second, &indexes, |_| {});
    }

    /// The plan's order by name. The lexicographic optimiser binds the head's
    /// variables in head order, which this body reverses.
    #[test]
    fn the_variable_order_names_the_plan() {
        let c = catalog(vec![("p", 2, vec![vec![1, 10]])]);
        assert_eq!(
            prepared_for(&c, "Answer(Y, X) :- p(X, Y).").variable_order(),
            ["Y", "X"]
        );
        assert_eq!(prepared_for(&c, "Q(X) :- p(X, c10).").variable_order(), [
            "X"
        ]);
    }

    /// A `_` is planned under the fresh `K<n>` name its rewrite gave it.
    #[test]
    fn a_placeholder_appears_in_the_order_under_its_fresh_name() {
        let c = catalog(vec![("r", 2, vec![vec![1, 2]])]);
        assert_eq!(prepared_for(&c, "Q(X) :- r(X, _).").variable_order(), [
            "X", "K0"
        ]);
    }

    /// R(X, P), S(X, Y), T(Y): X and Y are join keys, P payload.
    fn payload_catalog() -> Catalog {
        catalog(vec![("R", 2, vec![]), ("S", 2, vec![]), ("T", 1, vec![])])
    }

    const PAYLOAD_QUERY: &str = "Q(X, P, Y) :- R(X, P), S(X, Y), T(Y).";

    #[test]
    fn prepare_records_its_trie_levels_and_gives_them_to_the_specs() {
        let c = payload_catalog();
        let query = parse(PAYLOAD_QUERY);
        let keys = prepare(&c, &query, &lexicographic(), TrieLevels::JoinKeys).unwrap();
        assert_eq!(keys.trie_levels(), TrieLevels::JoinKeys);
        let levels: Vec<usize> = keys.indexes().iter().map(|spec| spec.levels).collect();
        assert_eq!(levels, vec![1, 2, 1]);
        let all = prepare(&c, &query, &lexicographic(), TrieLevels::All).unwrap();
        assert_eq!(all.trie_levels(), TrieLevels::All);
        assert!(all
            .indexes()
            .iter()
            .all(|spec| spec.levels == spec.columns.len()));
    }

    #[test]
    #[should_panic(expected = "trie levels")]
    fn a_sorted_trie_refuses_a_query_prepared_for_join_key_levels() {
        let c = payload_catalog();
        let keys = prepare(
            &c,
            &parse(PAYLOAD_QUERY),
            &lexicographic(),
            TrieLevels::JoinKeys,
        )
        .unwrap();
        let _ = build::<TreeTrie>(&c, &keys);
    }

    /// Each index's header carries its spec's level count.
    #[test]
    fn an_index_header_carries_its_level_count() {
        let c = payload_catalog();
        let keys = prepare(
            &c,
            &parse(PAYLOAD_QUERY),
            &lexicographic(),
            TrieLevels::JoinKeys,
        )
        .unwrap();
        let headers: Vec<(usize, usize)> = keys
            .indexes()
            .iter()
            .map(|spec| {
                let header = spec_header(spec, c.header(&spec.relation).unwrap());
                (header.arity(), header.levels())
            })
            .collect();
        assert_eq!(headers, vec![(2, 1), (2, 2), (1, 1)]);
    }

    type HashTrieSipKeys = HashTrie<
        kermit_iters::SipHashStrategy,
        kermit_ds::NoPruning,
        kermit_ds::EagerExpansion,
        kermit_ds::KeyLevels,
    >;

    #[test]
    #[should_panic(expected = "trie levels")]
    fn a_keys_hash_trie_refuses_a_query_prepared_for_all_levels() {
        let c = payload_catalog();
        let all = prepare(&c, &parse(PAYLOAD_QUERY), &lexicographic(), TrieLevels::All).unwrap();
        let _ = build::<HashTrieSipKeys>(&c, &all);
    }

    /// SNAP's `path3` (#116 design, Decision 5): exact sharing builds three
    /// `edge` tries under `keys` and two under `all`, and every structure
    /// answers alike.
    #[test]
    fn path3_builds_three_edge_tries_under_keys_and_two_under_all() {
        let c = catalog(vec![("edge", 2, vec![
            vec![1, 2],
            vec![2, 3],
            vec![3, 4],
            vec![4, 5],
        ])]);
        let query = parse("P(A, B, C, D) :- edge(A, B), edge(B, C), edge(C, D).");
        let keys = prepare(&c, &query, &lexicographic(), TrieLevels::JoinKeys).unwrap();
        let all = prepare(&c, &query, &lexicographic(), TrieLevels::All).unwrap();
        assert_eq!(keys.indexes().len(), 3);
        assert_eq!(all.indexes().len(), 2);
        let want = vec![vec![1, 2, 3, 4], vec![2, 3, 4, 5]];
        assert_eq!(
            join_with::<HashTrieSipKeys, HashTriejoin>(&c, &query, &lexicographic()),
            want
        );
        assert_eq!(
            join_with::<HashTrie, HashTriejoin>(&c, &query, &lexicographic()),
            want
        );
        assert_eq!(
            join_with::<TreeTrie, LeapfrogTriejoin>(&c, &query, &lexicographic()),
            want
        );
    }

    /// An all-constant atom multiplies the answers of a query whose index has
    /// no level: `r` carries no join key, and `s` holds `1` twice.
    #[test]
    fn a_count_multiplies_a_zero_level_index() {
        let c = catalog(vec![
            ("r", 1, vec![vec![1], vec![2]]),
            ("s", 1, vec![vec![1], vec![1]]),
        ]);
        let query = parse("Q(X) :- r(X), s(c1).");
        let keys = prepare(&c, &query, &lexicographic(), TrieLevels::JoinKeys).unwrap();
        assert_eq!(keys.indexes()[0].levels, 0);
        assert_eq!(
            join_with::<HashTrieSipKeys, HashTriejoin>(&c, &query, &lexicographic()),
            vec![vec![1], vec![1], vec![2], vec![2]]
        );
    }

    /// `HashIndex` keeps duplicate rows like `HashTrie`, so an all-constant
    /// atom multiplies the answer under `ProbeKeys` too: `s(c7, c8)` holds
    /// twice and `t(c5)` three times, so `r`'s two rows are answered six times
    /// each. A count of zero empties the product.
    #[test]
    fn checks_multiply_on_a_hash_index() {
        let c = catalog(vec![
            ("r", 1, vec![vec![1], vec![2]]),
            ("s", 2, vec![vec![7, 8], vec![7, 8], vec![9, 9]]),
            ("t", 1, vec![vec![5], vec![5], vec![5]]),
        ]);
        let multiplicity = |text: &str| {
            let prepared =
                prepare(&c, &parse(text), &lexicographic(), TrieLevels::ProbeKeys).unwrap();
            build::<HashIndex>(&c, &prepared).multiplicity()
        };
        assert_eq!(multiplicity("Q(X) :- r(X)."), 1);
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8)."), 2);
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8), t(c5)."), 6);
        assert_eq!(multiplicity("Q(X) :- r(X), s(c7, c8), s(c7, c9)."), 0);

        let query = parse("Q(X) :- r(X), s(c7, c8), t(c5).");
        let mut copies = vec![vec![1]; 6];
        copies.extend(vec![vec![2]; 6]);
        assert_eq!(
            join_with::<HashIndex, BinaryHashJoin>(&c, &query, &lexicographic()),
            copies
        );
        let none = parse("Q(X) :- r(X), s(c7, c9).");
        assert!(join_with::<HashIndex, BinaryHashJoin>(&c, &none, &lexicographic()).is_empty());
    }

    /// A query prepared for `ProbeKeys` names its atoms in join order and
    /// keys each index on the variables the earlier atoms bind. A structure
    /// with another policy must refuse it, as it refuses a `JoinKeys` plan.
    #[test]
    #[should_panic(expected = "trie levels")]
    fn a_sorted_trie_refuses_a_query_prepared_for_probe_key_levels() {
        let c = catalog(vec![("r", 2, vec![vec![1, 2]]), ("s", 2, vec![vec![2, 3]])]);
        let probe = prepare(
            &c,
            &parse("Q(X, Y, Z) :- r(X, Y), s(Y, Z)."),
            &lexicographic(),
            TrieLevels::ProbeKeys,
        )
        .unwrap();
        let _ = build::<TreeTrie>(&c, &probe);
    }

    // The pairing scenario: `tiny(C)`, `mid(B, C)`, `big(A, B)`. Under
    // `LexicographicOptimiser`'s plan `[B, C, A]` the derived join order is
    // `mid, tiny, big` and the System R search's is `tiny, mid, big`.

    /// The scenario's three relations, gathered at `level`.
    fn pairing_catalog(level: StatisticsLevel) -> Catalog {
        let big = (0..5)
            .flat_map(|a| (0..8).map(move |b| vec![a, b]))
            .collect();
        catalog_at(level, vec![
            ("tiny", 1, vec![vec![0]]),
            ("mid", 2, (0..8).map(|b| vec![b, b % 4]).collect()),
            ("big", 2, big),
        ])
    }

    fn pairing_query() -> JoinQuery { parse("Q(A, B, C) :- tiny(C), mid(B, C), big(A, B).") }

    /// Each index spec's `(relation, levels)`, in index order.
    fn joined(prepared: &Prepared) -> Vec<(&str, usize)> {
        prepared
            .indexes()
            .iter()
            .map(|spec| (spec.relation.as_str(), spec.levels))
            .collect()
    }

    /// Plans like `lexicographic`, paired with the search for the join order:
    /// the one combination whose own plan separates the derived rule from the
    /// search.
    struct LexicographicCostBased;

    impl QueryOptimiser for LexicographicCostBased {
        fn plan(&self, query: &JoinQuery, stats: &CatalogStats) -> QueryPlan {
            LexicographicOptimiser.plan(query, stats)
        }

        fn default_join_ordering(&self) -> JoinOrdering { JoinOrdering::CostBased }
    }

    const DERIVED_ORDER: [(&str, usize); 3] = [("mid", 0), ("tiny", 1), ("big", 1)];
    const SEARCHED_ORDER: [(&str, usize); 3] = [("tiny", 0), ("mid", 1), ("big", 1)];

    #[test]
    fn under_probe_keys_the_planner_chooses_the_join_order() {
        let c = pairing_catalog(StatisticsLevel::ColumnDistinct);
        let probe = |planner: &Planner| {
            prepare(&c, &pairing_query(), planner, TrieLevels::ProbeKeys).unwrap()
        };

        let derived = probe(&lexicographic());
        assert_eq!(joined(&derived), DERIVED_ORDER);
        let searched = probe(&planner_of(LexicographicCostBased));
        assert_eq!(joined(&searched), SEARCHED_ORDER);
        let cost_based = probe(&planner_of(CostBasedOptimiser::default()));
        assert_eq!(joined(&cost_based), SEARCHED_ORDER);

        // The executed body names the indexes in join order.
        for prepared in [&derived, &searched, &cost_based] {
            let body: Vec<String> = prepared
                .query()
                .body
                .iter()
                .map(|atom| atom.name.clone())
                .collect();
            assert_eq!(body, ["#0", "#1", "#2"]);
        }
    }

    #[test]
    fn with_join_order_overrides_the_optimisers_default() {
        let c = pairing_catalog(StatisticsLevel::ColumnDistinct);
        let probe = |planner: &Planner| {
            prepare(&c, &pairing_query(), planner, TrieLevels::ProbeKeys).unwrap()
        };

        let derived =
            Planner::with_join_order(Box::new(LexicographicCostBased), Box::new(DerivedJoinOrder));
        assert_eq!(joined(&probe(&derived)), DERIVED_ORDER);
        let searched = Planner::with_join_order(
            Box::new(LexicographicOptimiser),
            Box::new(CostBasedJoinOrder::default()),
        );
        assert_eq!(joined(&probe(&searched)), SEARCHED_ORDER);

        // The search reads distinct counts the optimiser does not.
        let thin = pairing_catalog(StatisticsLevel::TupleCounts);
        assert!(matches!(
            prepare(&thin, &pairing_query(), &searched, TrieLevels::ProbeKeys),
            Err(JoinError::MissingStatistics {
                required: StatisticsLevel::ColumnDistinct,
                available: StatisticsLevel::TupleCounts,
            })
        ));
    }

    /// Counts the calls to `join_order`, answering the derived rule.
    #[derive(Clone, Default)]
    struct JoinOrderSpy {
        calls: Rc<std::cell::Cell<usize>>,
    }

    impl JoinOrderOptimiser for JoinOrderSpy {
        fn join_order(
            &self, query: &JoinQuery, plan: &QueryPlan, stats: &CatalogStats,
        ) -> JoinOrder {
            self.calls.set(self.calls.get() + 1);
            DerivedJoinOrder.join_order(query, plan, stats)
        }
    }

    #[test]
    fn other_policies_never_ask_for_a_join_order() {
        let c = pairing_catalog(StatisticsLevel::TupleCounts);
        let spy = JoinOrderSpy::default();
        let planner =
            Planner::with_join_order(Box::new(LexicographicOptimiser), Box::new(spy.clone()));
        for levels in [TrieLevels::All, TrieLevels::JoinKeys] {
            prepare(&c, &pairing_query(), &planner, levels).unwrap();
            assert_eq!(spy.calls.get(), 0, "{levels:?}");
        }
        prepare(&c, &pairing_query(), &planner, TrieLevels::ProbeKeys).unwrap();
        assert_eq!(spy.calls.get(), 1);
    }
}

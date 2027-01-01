//! Selection: roots → where → walk → keep → search → order → limit, and the
//! projection and envelope downstream.
//!
//! A [`Selection`] borrows the snapshot, so it carries full entities while the
//! ordered id list stays the only thing a renderer may walk (DEC-007). The same
//! engine serves `query` and `get`: `get` is selection with explicit roots, no
//! fields, no keys, no cap at all and no traversal, which is why it cannot
//! truncate (DEC-001 rules 4 and 8) and never carries a [`Walk`].
//!
//! The walk — when the request supplied `follow` or `backlinks` — runs on the
//! snapshot's full entities, after the roots are resolved and filtered by
//! `where`, and before ordering. That is why a `select` hiding a reference field
//! cannot erase connectivity, and why the result limit cannot widen what the walk
//! discovered (§4, §7.1).
//!
//! `keep` filters the answer and not the walk (DEC-046): what fails it is still
//! walked through, and the walk's own account — `frontier`, `dangling`, its
//! truncation — still covers it.
//!
//! `search` filters the answer in the same way, and without `order` keys ranks it.
//! Its statistics are the whole store's, so no filter or walk moves a score.
//!
//! The envelope's `dangling` member is now the walk's diagnostics and the
//! conditional `traversal` member is its provenance; both are derived here,
//! after the limit, and both read references only through
//! [`crate::entity::scan_refs`].
//!
//! Nothing here touches the filesystem: the envelope is a pure function of a
//! selection, so query and get tests need no store on disk.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::entity::{ENTITY_ID, Entities, Reference, is_reserved_time, scan_refs, stored_entity};
use crate::error::Reject;
use crate::fields::Fields;
use crate::id::Id;
use crate::order::{self, SortKey};
use crate::predicate::Predicate;
use crate::relation;
use crate::search;
use crate::spec::{DEFAULT_BUDGET, DEFAULT_DEPTH, Limit, Spec};
use crate::walk::{self, Walk};

/// An ordered, deduped, post-limit view of the snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct Selection<'a> {
    /// The selected ids: ordered, deduped, already truncated to the limit.
    pub ids: Vec<&'a Id>,
    /// The snapshot itself, for full entities; it never widens [`Self::ids`].
    pub store: &'a Entities,
    /// The fields to project; `None` means the default, [`Self::shows`].
    pub fields: Option<&'a [String]>,
    /// Roots that named no stored entity, in `from` order and unique.
    pub missing: Vec<&'a Id>,
    /// Whether rows were actually omitted.
    pub truncated: bool,
    /// Why rows were omitted, unique and ordered.
    pub reasons: Vec<Reason>,
    /// The walk this selection came from, `Some` exactly when the request
    /// supplied `follow` or `backlinks`.
    ///
    /// A walk is provenance, never an order: [`Self::ids`] stays the only list a
    /// renderer may walk, and the limit applies after ordering, so carrying a
    /// walk never widens the result past `limit`.
    ///
    /// The envelope and the Markdown notice are pure functions of the selection
    /// (DEC-012), so carrying the walk is what lets either say what a traversal
    /// did; `get` never carries one.
    pub walk: Option<Walk<'a>>,
    /// The words the selection was searched for, so that a printer can show the
    /// matching text of the returned entities and of no others.
    pub search: Option<&'a search::Query>,
}

impl<'a> Selection<'a> {
    /// Whether `field` of a selected entity is part of the answer (DEC-055).
    /// Identity always is (DEC-001 rule 8); without a field list so is every
    /// field but the reserved times; with one, exactly the fields it names.
    pub fn shows(&self, field: &str) -> bool {
        field == ENTITY_ID
            || match self.fields {
                None => !is_reserved_time(field),
                Some(fields) => fields.iter().any(|name| name == field),
            }
    }

    /// The full stored entity behind one of the selection's ids.
    pub fn entity(&self, id: &Id) -> &'a Map<String, Value> {
        stored_entity(self.store, id)
            .as_object()
            .expect("the snapshot is validated: an entity is an object")
    }
}

/// Why a selection is incomplete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The traversal budget declined a permitted expansion, so discovery
    /// stopped (§7.3, §8.3).
    TraversalBudget,
    /// The result cap omitted rows.
    ResultLimit,
}

impl Reason {
    /// The envelope's spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Reason::TraversalBudget => "traversal_budget",
            Reason::ResultLimit => "result_limit",
        }
    }
}

/// Selects from `store` as `spec` asks.
pub fn select<'a>(store: &'a Entities, spec: &'a Spec) -> Result<Selection<'a>, Reject> {
    run(
        store,
        Request {
            roots: spec.from.as_deref(),
            r#where: spec.r#where.as_ref(),
            keep: spec.keep.as_ref(),
            fields: spec.select.as_deref(),
            keys: &spec.order,
            limit: spec.limit,
            follow: spec.follow.as_ref(),
            backlinks: spec.backlinks.as_ref(),
            depth: spec.depth,
            budget: spec.budget,
            search: spec.search.as_ref(),
        },
    )
}

/// `get`'s constructor: the explicit roots, in order and deduped, with no
/// projection, no ordering, no traversal and no cap at all.
///
/// It runs the same engine as [`select`]; what it does not do is start from a
/// parsed spec, because a spec can ask for the default limit and `get` must
/// never truncate (DEC-001 rule 4).
pub fn get<'a>(store: &'a Entities, ids: &'a [Id]) -> Selection<'a> {
    run(
        store,
        Request {
            roots: Some(ids),
            // `get` takes explicit roots and never filters them.
            r#where: None,
            keep: None,
            fields: None,
            keys: &[],
            limit: Limit::unlimited(),
            // `get` never traverses: no direction is followed, so no walk runs
            // whatever the depth says.
            follow: None,
            backlinks: None,
            depth: DEFAULT_DEPTH,
            // `get` passes the default budget for coherence only: no walk runs,
            // so no expansion can spend it.
            budget: DEFAULT_BUDGET,
            search: None,
        },
    )
    .expect("get supplies no sort keys, so no sort value is validated")
}

/// Everything one selection request carries.
///
/// One value rather than positional parameters: PHASE-02 added the traversal
/// budget as a field here and PHASE-03 added the root predicate to **this same
/// value** (EX-13), so clippy's `too_many_arguments` is never the design
/// constraint.
/// Every field borrows from the specification the caller holds, so a request
/// copies no request data.
struct Request<'a> {
    roots: Option<&'a [Id]>,
    r#where: Option<&'a Predicate>,
    keep: Option<&'a Predicate>,
    fields: Option<&'a [String]>,
    keys: &'a [SortKey],
    limit: Limit,
    follow: Option<&'a Fields>,
    backlinks: Option<&'a Fields>,
    depth: u64,
    budget: u64,
    search: Option<&'a search::Query>,
}

/// Roots → where → walk → keep → search → order → limit. Both public constructors
/// are this one call.
fn run<'a>(store: &'a Entities, request: Request<'a>) -> Result<Selection<'a>, Reject> {
    let mut ids: Vec<&'a Id> = Vec::new();
    let mut missing: Vec<&'a Id> = Vec::new();
    let mut seen = BTreeSet::new();

    match request.roots {
        None => ids.extend(store.keys()),
        Some(roots) => {
            for root in roots {
                if !seen.insert(root.as_str()) {
                    continue;
                }

                match store.get_key_value(root) {
                    Some((id, _)) => ids.push(id),
                    None => missing.push(root),
                }
            }
        }
    }

    // §7.1, §10.1 inv. 2: `where` filters ROOTS ONLY, and it runs here — after
    // the roots are resolved and before the walk, so a filtered-out root starts
    // no traversal. A supplied root that is filtered out is omitted and is NOT
    // `missing`, because `missing` was recorded above. What the walk reached is
    // `keep`'s to filter, never this predicate's.
    retain(&mut ids, store, request.r#where);

    // A supplied direction is a traversal even when it names nothing to follow,
    // so `follow: []` still walks — and therefore still reports.
    let walk = if request.follow.is_some() || request.backlinks.is_some() {
        let walked = walk::walk(
            store,
            &ids,
            request.follow,
            request.backlinks,
            request.depth,
            request.budget,
        );
        ids = walked.order.clone();

        Some(walked)
    } else {
        None
    };

    // DEC-046: `keep` filters the answer, roots included, and leaves `walk` as the
    // walk recorded it. Before the sort and the cap, so `limit` counts kept entities.
    retain(&mut ids, store, request.keep);

    // Best first. Order keys then replace the ranking, and search has only filtered.
    // The whole store is passed, so that what was dropped still counts in the scores.
    if let Some(query) = request.search {
        ids = search::rank(store, query, &ids);
    }

    order::sort_ids(&mut ids, store, request.keys)?;

    let cap = request.limit.cap();

    let mut truncated = false;
    let mut reasons = Vec::new();

    // §8.3 fixes the order reasons can occur: discovery stopped first, then
    // ordered rows omitted. A walk that is not exhausted truncated nothing, and
    // a depth boundary is never a reason.
    if let Some(walk) = &walk
        && walk.exhausted
    {
        truncated = true;
        reasons.push(Reason::TraversalBudget);
    }

    if let Some(cap) = cap
        && ids.len() as u64 > cap
    {
        ids.truncate(cap as usize);
        truncated = true;
        reasons.push(Reason::ResultLimit);
    }

    Ok(Selection {
        ids,
        store,
        fields: request.fields,
        missing,
        truncated,
        reasons,
        walk,
        search: request.search,
    })
}

/// Drops the ids whose entity fails `predicate`; no predicate drops none.
fn retain(ids: &mut Vec<&Id>, store: &Entities, predicate: Option<&Predicate>) {
    if let Some(predicate) = predicate {
        let predicate = relation::resolve(predicate, store);

        ids.retain(|id| predicate.holds(stored_entity(store, id)));
    }
}

/// Projects each selected entity to a flat, field-filtered object.
///
/// `rec_id` is present whatever `select` says, a selected field the entity lacks is
/// omitted rather than nulled, and a referenced entity is never inlined. The
/// objects are ordinary values: the canonical key order is applied at the byte
/// boundary, so the `select` set cannot influence it.
pub fn project(selection: &Selection<'_>) -> Vec<Value> {
    selection
        .ids
        .iter()
        .map(|id| project_one(selection, id))
        .collect()
}

fn project_one(selection: &Selection<'_>, id: &Id) -> Value {
    let mut object: Map<String, Value> = selection
        .entity(id)
        .iter()
        .filter(|(field, _)| selection.shows(field))
        .map(|(field, value)| (field.clone(), value.clone()))
        .collect();
    object.insert(ENTITY_ID.to_owned(), Value::String(id.as_str().to_owned()));

    Value::Object(object)
}

/// The reply of `find`: the selection's entities, projected as [`project`] does,
/// each beside a snippet of its stored text, which is beside the entity so that no
/// stored field can collide with it. A walk's `dangling` and `traversal` are
/// `query`'s to report; that it was cut short is reported here too, so that no
/// hits is not read as absence.
///
/// # Panics
///
/// If the selection was not searched.
pub(crate) fn hits(selection: &Selection<'_>) -> Value {
    let query = selection
        .search
        .expect("`find` refuses a specification without `search`");
    let hits = selection
        .ids
        .iter()
        .map(|id| {
            let mut hit = json!({
                "snippet": search::snippet(stored_entity(selection.store, id), query),
            });
            hit["entity"] = project_one(selection, id);

            hit
        })
        .collect();

    let mut reply = json!({
        "missing": selection.missing,
        "truncated": selection.truncated,
        "truncation_reasons": reasons(selection),
    });
    reply["hits"] = Value::Array(hits);

    reply
}

/// The `truncation_reasons` member's strings.
fn reasons(selection: &Selection<'_>) -> Vec<&'static str> {
    selection
        .reasons
        .iter()
        .map(|reason| reason.as_str())
        .collect()
}

/// The query/get response envelope: the projected objects plus every diagnostic,
/// present even when empty or false.
///
/// The five 0.1 members are always there; `traversal` is the one conditional
/// member, present exactly when the selection came from a walk (§8.1).
pub fn envelope(selection: &Selection<'_>) -> Value {
    // Empty without a walk, so the member is always there.
    let dangling = selection
        .walk
        .as_ref()
        .map_or(&[][..], |walk| &walk.dangling);

    let mut envelope = json!({
        "missing": selection.missing,
        "dangling": dangling,
        "truncated": selection.truncated,
        "truncation_reasons": reasons(selection),
    });

    // Inside `json!` every returned entity would be copied a second time.
    envelope["objects"] = Value::Array(project(selection));

    if let Some(walk) = &selection.walk {
        envelope["traversal"] = traversal(selection, walk);
    }

    envelope
}

/// The conditional `traversal` member, present exactly when the request started a
/// walk, which is why `get`, a from/select/order/limit query, a depth-only query and a
/// budget-only query all keep the five 0.1 keys (§8.1).
///
/// Its three views have three different scopes. `depths` and `edges` are
/// **result-scoped** — they are derived from the returned objects after the
/// limit, so an id the limit omitted has no entry — while `frontier` is
/// **walk-scoped**, the walk's own account, which the limit cannot cut (§8.2).
fn traversal<'a>(selection: &Selection<'a>, walk: &Walk<'a>) -> Value {
    json!({
        "depths": depths(selection, walk),
        "edges": edges(selection),
        "frontier": walk.frontier,
    })
}

/// One integer per **returned** id: the walk's minimum discovery depth, roots 0.
fn depths<'a>(selection: &Selection<'a>, walk: &Walk<'a>) -> BTreeMap<&'a Id, u64> {
    selection
        .ids
        .iter()
        .map(|id| {
            // A silently omitted depth would be an envelope lying about a
            // returned object.
            let depth = walk.depths.get(id).copied().unwrap_or_else(|| {
                panic!("every returned id was discovered, so the walk recorded its depth: {id}")
            });

            (*id, depth)
        })
        .collect()
}

/// The induced subgraph of the returned objects, in **result order**.
///
/// Derived after the limit, from each returned id's full **stored** entity:
/// every reference [`scan_refs`] reports is a candidate, and a pair is kept only
/// when its target is a returned id too, so dangling targets are never edges. A
/// returned node that was never expanded still contributes, and an edge in a
/// field the traversal never named counts when both endpoints are returned:
/// because the scan reads full entities, a `select` that hides the reference
/// field cannot erase connectivity. Pairs are deduped by
/// `(source, field, target)`, keeping the first occurrence, so one target
/// reachable twice through one field is one edge.
///
/// The trap this order guards (DEC-014): **discovery order is not result
/// order**. `selection.ids` is post-order and post-limit, and `edges` is an
/// account of what was returned, never a second account of the walk.
fn edges<'a>(selection: &Selection<'a>) -> Vec<Reference<'a>> {
    let returned: BTreeSet<&str> = selection.ids.iter().map(|id| id.as_str()).collect();
    let mut seen = BTreeSet::new();

    selection
        .ids
        .iter()
        .flat_map(|&source| {
            scan_refs(stored_entity(selection.store, source)).map(move |(field, target)| {
                Reference {
                    source,
                    field,
                    target,
                }
            })
        })
        .filter(|edge| returned.contains(edge.target) && seen.insert(*edge))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    use crate::spec;

    fn store(entities: &[Value]) -> Entities {
        entities
            .iter()
            .map(|entity| {
                let id = entity["rec_id"]
                    .as_str()
                    .expect("every fixture names its rec_id");
                (Id::new(id), entity.clone())
            })
            .collect()
    }

    /// `count` entities named `id-000`, `id-001`, …
    fn numbered(count: u32) -> Entities {
        let entities: Vec<Value> = (0..count)
            .map(|index| json!({"rec_id": format!("id-{index:03}")}))
            .collect();

        store(&entities)
    }

    fn parse(input: Value) -> Spec {
        spec::parse(&input).expect("the fixture specification is valid")
    }

    fn selected(selection: &Selection<'_>) -> Vec<String> {
        selection.ids.iter().map(|id| id.to_string()).collect()
    }

    fn absent(selection: &Selection<'_>) -> Vec<String> {
        selection.missing.iter().map(|id| id.to_string()).collect()
    }

    fn projected(selection: &Selection<'_>) -> Vec<Value> {
        project(selection)
    }

    fn sample() -> Entities {
        store(&[
            json!({"rec_id": "a", "title": "alpha", "priority": 3}),
            json!({"rec_id": "b", "title": "beta", "priority": 1}),
            json!({"rec_id": "c", "title": "gamma", "priority": 2}),
        ])
    }

    #[test]
    fn roots_follow_from_in_its_own_order_and_dedupe_keeps_the_first_occurrence() {
        let store = sample();
        let spec = parse(json!({"from": ["c", "a", "c", "b"]}));
        let selection = select(&store, &spec).expect("every root exists");

        assert_eq!(selected(&selection), ["c", "a", "b"]);
        assert!(selection.missing.is_empty());
    }

    #[test]
    fn an_absent_from_roots_every_id_in_id_order() {
        let store = sample();
        let spec = parse(json!({}));
        let selection = select(&store, &spec).expect("nothing to sort");

        assert_eq!(selected(&selection), ["a", "b", "c"]);
    }

    #[test]
    fn missing_roots_are_excluded_reported_in_from_order_and_unique() {
        let store = sample();
        let spec = parse(json!({"from": ["gone", "a", "also-gone", "gone", "b"]}));
        let selection = select(&store, &spec).expect("the present roots select");

        assert_eq!(selected(&selection), ["a", "b"]);
        assert_eq!(absent(&selection), ["gone", "also-gone"]);
        assert_eq!(
            envelope(&selection)["missing"],
            json!(["gone", "also-gone"])
        );
    }

    #[test]
    fn order_replaces_discovery_order_wholesale_and_an_empty_order_keeps_it() {
        let store = sample();
        let discovery = parse(json!({"from": ["c", "a", "b"]}));
        let sorted = parse(json!({"from": ["c", "a", "b"], "order": [{"field": "title"}]}));
        let empty = parse(json!({"from": ["c", "a", "b"], "order": []}));

        assert_eq!(
            selected(&select(&store, &sorted).expect("strings sort")),
            ["a", "b", "c"]
        );
        assert_eq!(
            selected(&select(&store, &empty).expect("nothing to sort")),
            ["c", "a", "b"]
        );
        assert_eq!(
            selected(&select(&store, &discovery).expect("nothing to sort")),
            ["c", "a", "b"]
        );
    }

    #[test]
    fn a_selection_carries_its_query() {
        let store = sample();
        let searched = parse(json!({"search": "alpha"}));
        let unsearched = parse(json!({}));

        let selection = select(&store, &searched).expect("nothing to sort");
        assert_eq!(selection.search, searched.search.as_ref());
        assert_eq!(selected(&selection), ["a"]);

        let selection = select(&store, &unsearched).expect("nothing to sort");
        assert_eq!(selection.search, None);
        assert_eq!(get(&store, &[Id::new("a")]).search, None);
    }

    #[test]
    fn the_limit_is_applied_after_ordering() {
        let store = sample();
        let spec = parse(json!({"order": [{"field": "priority"}], "limit": 2}));
        let selection = select(&store, &spec).expect("numbers sort");

        assert_eq!(selected(&selection), ["b", "c"]);
        assert!(selection.truncated);
        assert_eq!(selection.reasons, vec![Reason::ResultLimit]);
    }

    #[test]
    fn the_default_limit_is_one_hundred_and_only_a_real_omission_truncates() {
        let exactly = numbered(100);
        let overflow = numbered(101);
        let spec = parse(json!({}));

        let fitting = select(&exactly, &spec).expect("nothing to sort");
        assert_eq!(fitting.ids.len(), 100);
        assert!(!fitting.truncated);
        assert!(fitting.reasons.is_empty());

        let capped = select(&overflow, &spec).expect("nothing to sort");
        assert_eq!(capped.ids.len(), 100);
        assert!(capped.truncated);
        assert_eq!(capped.reasons, vec![Reason::ResultLimit]);
        assert_eq!(
            envelope(&capped)["truncation_reasons"],
            json!(["result_limit"])
        );
        assert_eq!(envelope(&fitting)["truncated"], json!(false));
    }

    #[test]
    fn an_unsortable_order_value_is_rejected_through_select() {
        let store = store(&[json!({"rec_id": "a", "tags": ["storage"]})]);
        let spec = parse(json!({"order": [{"field": "tags"}]}));

        assert_eq!(
            select(&store, &spec),
            Err(Reject::UnsortableValue {
                id: "a".to_owned(),
                field: "tags".to_owned(),
                found: "an array".to_owned(),
            })
        );
    }

    #[test]
    fn an_entity_keep_drops_is_never_sorted() {
        let store = store(&[
            json!({"rec_id": "a", "status": "open", "size": 1}),
            json!({"rec_id": "b", "status": "done", "size": [1]}),
        ]);
        let spec = parse(json!({"keep": {"status": "open"}, "order": [{"field": "size"}]}));

        assert_eq!(
            selected(&select(&store, &spec).expect("the kept value sorts")),
            ["a"]
        );
    }

    #[test]
    fn project_gives_rec_id_only_for_an_empty_select_and_naming_rec_id_is_a_no_op() {
        let store = store(&[json!({"rec_id": "a", "title": "alpha", "body": "text"})]);

        for fields in [json!([]), json!(["rec_id"])] {
            let spec = parse(json!({"select": fields}));
            let selection = select(&store, &spec).expect("nothing to sort");

            assert_eq!(projected(&selection), [json!({"rec_id": "a"})]);
        }

        let spec = parse(json!({"select": ["title", "rec_id"]}));
        let selection = select(&store, &spec).expect("nothing to sort");

        assert_eq!(
            projected(&selection),
            [json!({"rec_id": "a", "title": "alpha"})]
        );
    }

    #[test]
    fn a_selected_field_the_entity_lacks_is_omitted_not_null() {
        let store = sample();
        let spec = parse(json!({"from": "a", "select": ["title", "body"]}));
        let selection = select(&store, &spec).expect("nothing to sort");
        let objects = projected(&selection);

        assert_eq!(objects, [json!({"rec_id": "a", "title": "alpha"})]);
        assert!(
            !objects[0]
                .as_object()
                .expect("a projected entity is an object")
                .contains_key("body")
        );
    }

    #[test]
    fn the_select_set_never_determines_the_objects_key_order() {
        let store = store(&[json!({"rec_id": "a", "zebra": 1, "alpha": 2, "title": "t"})]);
        let spec = parse(json!({"select": ["zebra", "alpha"]}));
        let selection = select(&store, &spec).expect("nothing to sort");
        let objects = projected(&selection);
        let keys: Vec<&str> = objects[0]
            .as_object()
            .expect("a projected entity is an object")
            .keys()
            .map(String::as_str)
            .collect();

        assert_eq!(keys, ["alpha", "rec_id", "zebra"]);
    }

    #[test]
    fn projection_is_flat_and_never_inlines_a_referenced_entity() {
        let store = store(&[
            json!({"rec_id": "a", "title": "alpha", "questions": [{"rec_id": "b"}]}),
            json!({"rec_id": "b", "title": "beta"}),
        ]);
        let spec = parse(json!({"from": "a"}));
        let selection = select(&store, &spec).expect("nothing to sort");

        assert_eq!(
            projected(&selection),
            [json!({"rec_id": "a", "title": "alpha", "questions": [{"rec_id": "b"}]})]
        );
    }

    #[test]
    fn the_envelope_always_carries_every_diagnostics_field() {
        let store = sample();
        let spec = parse(json!({"from": ["a", "gone"]}));
        let selection = select(&store, &spec).expect("the present root selects");

        assert_eq!(
            envelope(&selection),
            json!({
                "objects": [{"rec_id": "a", "title": "alpha", "priority": 3}],
                "missing": ["gone"],
                "dangling": [],
                "truncated": false,
                "truncation_reasons": []
            })
        );
    }

    #[test]
    fn get_dedupes_its_roots_and_reports_the_absent_ones() {
        let store = sample();
        let roots = ["c", "a", "c", "gone"].map(Id::new);
        let selection = get(&store, &roots);

        assert_eq!(selected(&selection), ["c", "a"]);
        assert_eq!(absent(&selection), ["gone"]);
        assert!(!selection.truncated);
    }

    #[test]
    fn get_is_select_with_an_explicit_from_and_no_projection() {
        let store = sample();
        let spec = parse(json!({"from": ["c", "a"]}));
        let selected_by_spec = select(&store, &spec).expect("the roots exist");
        let roots = [Id::new("c"), Id::new("a")];
        let selected_by_get = get(&store, &roots);

        assert_eq!(
            envelope(&selected_by_get),
            envelope(&selected_by_spec),
            "one engine, one envelope"
        );
    }
}

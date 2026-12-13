use soar_core::cli::Agent;
use soar_core::config::SpMode;
use soar_core::smem::{CueAttr, CueEl, CueKind, LVal, SMemDB};
use soar_core::store::{get_smem, put_smem};
use soar_core::sym::Sym;

fn run_cmd(ag: &mut Agent, line: &str) -> String {
    let (stream, res) = ag.execute_parts(line);
    assert!(!ag.last_err, "command failed: `{line}` -> stream={stream:?} res={res:?}");
    format!("{stream}{res}")
}

#[test]
fn hash_index_invariants_and_persistence_roundtrip() {
    let mut db = SMemDB::default();
    db.base_level = true;
    let rel_causes = db.new_lti(); // @1
    let rel_inhibits = db.new_lti(); // @2
    let n_smoke = db.new_lti(); // @3
    let n_fire = db.new_lti(); // @4
    let n_rain = db.new_lti(); // @5

    db.write(rel_causes, &[(Sym::str("name"), LVal::Const(Sym::str("causes")))], true, true);
    db.write(rel_inhibits, &[(Sym::str("name"), LVal::Const(Sym::str("inhibits")))], true, true);
    db.write(
        n_smoke,
        &[
            (Sym::str("name"), LVal::Const(Sym::str("smoke"))),
            (Sym::Id(rel_causes), LVal::Lti(n_fire)),
        ],
        true,
        true,
    );
    db.write(
        n_rain,
        &[
            (Sym::str("name"), LVal::Const(Sym::str("rain"))),
            (Sym::Id(rel_inhibits), LVal::Lti(n_fire)),
        ],
        true,
        true,
    );
    db.write(n_fire, &[(Sym::str("name"), LVal::Const(Sym::str("fire")))], true, true);

    assert!(db.has_lti(rel_causes));
    assert!(db.has_sym(&Sym::Id(rel_causes)));
    assert_eq!(db.edges_of(n_smoke).len(), 2);

    // Exact hyperedge lookup via hash-indexed CueEl
    let q_causes_fire = [CueEl::exact(Sym::Id(rel_causes), CueKind::Lti(n_fire), true)];
    assert_eq!(db.query(&q_causes_fire, &[], false), Some(n_smoke));

    // Wildcard attribute query (`^<anyrel> @4`) finds both @3 and @5
    let q_any_rel_fire = [CueEl {
        attr: CueAttr::Any,
        kind: CueKind::Lti(n_fire),
        pos: true,
        attr_var: None,
        val_var: None,
        attr_is_root: false,
        val_is_root: false,
    }];
    let mut both = db.query_n(&q_any_rel_fire, &[], false, 10);
    both.sort_unstable();
    assert_eq!(both, vec![n_smoke, n_rain]);

    // Customize independent hyperedge weights (attr_weight vs val weight) and round-trip store
    {
        let mut e = db.edges.iter().find(|e| e.lti == n_smoke && e.attr == Sym::Id(rel_causes)).unwrap().clone();
        e.weight = 0.75;
        e.attr_weight = 0.25;
        let idx = db.edges.iter().position(|x| x.row == e.row).unwrap();
        db.edges[idx] = e;
    }
    db.spreading = true;
    db.sp_mode = SpMode::MonteCarlo;
    db.sp_walks = 128;
    db.precalculate();

    let toks = put_smem(&db);
    let restored = get_smem(&toks).expect("round-tripped SMemDB");
    assert_eq!(restored.ltis.len(), db.ltis.len());
    let re_edge = restored
        .edges
        .iter()
        .find(|e| e.lti == n_smoke && e.attr == Sym::Id(rel_causes))
        .expect("restored hyperedge");
    assert!((re_edge.weight - 0.75).abs() < 1e-12);
    assert!((re_edge.attr_weight - 0.25).abs() < 1e-12);
    assert_eq!(restored.query(&q_causes_fire, &[], false), Some(n_smoke));
    assert!(restored.spread.mc_walks.contains_key(&n_smoke));
}

#[test]
fn hyperedge_cli_and_kernel_agent_store_retrieve_query_unification() {
    let mut ag = Agent::new();
    run_cmd(&mut ag, "smem --set learning on");
    // Allocate <r1>=@1, <r2>=@2, <target>=@3, <a>=@4, <b>=@5 in explicit clause order
    run_cmd(
        &mut ag,
        "smem --add {(<r1> ^name causes) (<r2> ^name prevents) (<target> ^name goal-state) (<a> ^name node-a ^role <r1> ^<r1> <target>) (<b> ^name node-b ^role <r2> ^<r1> <target>)}",
    );
    let printed = run_cmd(&mut ag, "print @4");
    assert!(printed.contains("^@1 @3"), "expected hyperedge @1 -> @3 in print @4, got: {printed}");

    let q_exact = run_cmd(&mut ag, "smem --query {(<x> ^@1 @3)} 5");
    assert!(q_exact.contains("@4") && q_exact.contains("@5"), "expected both @4 and @5: {q_exact}");

    // Boost @4 recency so without variable unification (`^<rel> <t> ^role <rel>`) @4 would win
    let _ = run_cmd(&mut ag, "smem --query {(<x> ^name node-b)}");
    let _ = run_cmd(&mut ag, "smem --query {(<x> ^name node-b)}");

    run_cmd(
        &mut ag,
        r#"sp {step1*retrieve-target
            (state <s> ^superstate nil ^smem.command <cmd> -^phase2)
        -->
            (<cmd> ^query <q>)
            (<q> ^name goal-state)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {step1*save-target
            (state <s> ^superstate nil ^smem.result.retrieved <t> ^smem.command <cmd> -^phase2)
            (<cmd> ^query <q>)
            (<q> ^name goal-state)
        -->
            (<s> ^operator <o> + =)
            (<o> ^name query-unified ^target <t>)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {apply*query-unified
            (state <s> ^operator <o> ^smem.command <cmd>)
            (<o> ^name query-unified ^target <t>)
            (<cmd> ^query <oldq>)
        -->
            (<cmd> ^query <oldq> - ^query <nq>)
            (<nq> ^<rel> <t> ^role <rel>)
            (<s> ^phase2 yes)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {step3*store-new-hyperedge
            (state <s> ^phase2 yes ^smem.result.retrieved <winner> -^stored-hyper)
            (<winner> ^name <wname> ^role <r>)
        -->
            (<s> ^operator <o> + >)
            (<o> ^name store-hyper ^winner-name <wname> ^rel <r> ^winner <winner>)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {apply*store-hyper
            (state <s> ^operator <o> ^smem.command <cmd>)
            (<o> ^name store-hyper ^winner-name <wname> ^rel <r> ^winner <w>)
            (<cmd> ^query <nq>)
        -->
            (<cmd> ^query <nq> - ^store <new-node>)
            (<new-node> ^name derived ^<r> <w>)
            (<s> ^winner-name <wname> ^stored-hyper <new-node>)
        }"#,
    );

    run_cmd(&mut ag, "run 4");
    let s1 = run_cmd(&mut ag, "print s1");
    assert!(
        s1.contains("^winner-name node-a"),
        "multi-clause hyperedge variable unification must pick node-a (@3), got:\n{s1}"
    );
    let p6 = run_cmd(&mut ag, "print @6");
    assert!(p6.contains("^@1 @4") && p6.contains("^name derived"), "stored hyperedge @6:\n{p6}");
}

#[test]
fn ppr_matrix_exact_power_series_over_hyperedges() {
    let mut db = SMemDB::default();
    db.base_level = true;
    db.spreading = true;
    db.sp_mode = SpMode::PprMatrix;
    db.sp_continue = 0.85;
    db.sp_depth = 6;
    db.sp_limit = 10_000;
    db.sp_baseline = 1e-9;

    let n: Vec<u64> = (0..6).map(|_| db.new_lti()).collect();
    db.write(
        n[0],
        &[
            (Sym::Id(n[1]), LVal::Lti(n[2])),
            (Sym::str("link"), LVal::Lti(n[3])),
        ],
        true,
        true,
    );
    db.write(n[1], &[(Sym::str("link"), LVal::Lti(n[4]))], true, true);
    db.write(
        n[2],
        &[
            (Sym::Id(n[1]), LVal::Lti(n[4])),
            (Sym::str("back"), LVal::Lti(n[0])),
        ],
        true,
        true,
    );
    db.write(n[3], &[(Sym::str("link"), LVal::Lti(n[5]))], true, true);
    db.write(n[4], &[(Sym::str("link"), LVal::Lti(n[5])), (Sym::str("tag"), LVal::Const(Sym::str("cand")))], true, true);
    db.write(n[5], &[(Sym::str("link"), LVal::Lti(n[2])), (Sym::str("tag"), LVal::Const(Sym::str("cand")))], true, true);

    for e in &mut db.edges {
        if e.val.is_lti() {
            e.weight = 1.0;
        }
        if e.lti == n[0] && e.attr == Sym::Id(n[1]) {
            e.weight = 3.0;
            e.attr_weight = 1.5;
        } else if e.lti == n[0] {
            e.weight = 0.5;
        } else if e.lti == n[2] && e.attr == Sym::Id(n[1]) {
            e.weight = 2.0;
            e.attr_weight = 0.5;
        }
    }
    db.spread.csr.dirty = true;

    let mut w_dense = [[0.0f64; 6]; 6];
    let raw = [
        (0, 1, 1.5),
        (0, 2, 3.0),
        (0, 3, 0.5),
        (1, 4, 1.0),
        (2, 1, 0.5),
        (2, 4, 2.0),
        (2, 0, 1.0),
        (3, 5, 1.0),
        (4, 5, 1.0),
        (5, 2, 1.0),
    ];
    let mut row_sums = [0.0f64; 6];
    for &(u, _, w) in &raw {
        row_sums[u] += w;
    }
    for &(u, v, w) in &raw {
        w_dense[u][v] += w / row_sums[u];
    }

    // Compute exact per-source truncated PPR rows r_s = sum_{t=1}^D alpha^t (W^T)^t e_s,
    // row-normalized to pi_s = r_s / sum_u r_{s,u}, and multiplied by WMA odds f(x) = x / (1 + x)
    let mut expected_spread = [0.0f64; 6];
    for &(src_idx, wma_x) in &[(0usize, 7.0f64), (1usize, 3.0f64)] {
        let mut r_row = [0.0f64; 6];
        let mut cur = [0.0f64; 6];
        cur[src_idx] = 1.0;
        for _step in 1..=db.sp_depth {
            let mut nxt = [0.0f64; 6];
            for u in 0..6 {
                for v in 0..6 {
                    nxt[v] += db.sp_continue * cur[u] * w_dense[u][v];
                }
            }
            for v in 0..6 {
                r_row[v] += nxt[v];
            }
            cur = nxt;
        }
        let row_total: f64 = r_row.iter().sum();
        let f_s = wma_x / (1.0 + wma_x);
        for v in 0..6 {
            expected_spread[v] += f_s * (r_row[v] / row_total);
        }
    }

    db.sp_sync(&[(2, 100), (4, 200)], &|g| match g {
        100 => n[0],
        200 => n[1],
        _ => 0,
    });
    db.sp_wma_source = true;
    db.calc_spread(&n, &|l| {
        if l == n[0] {
            Some(7.0)
        } else if l == n[1] {
            Some(3.0)
        } else {
            None
        }
    }, None);

    assert_eq!(db.spread.csr.nodes.len(), 6);
    for (idx, &lti) in n.iter().enumerate() {
        let got = db.spread_of(lti);
        let want = expected_spread[idx];
        assert!(
            (got - want).abs() < 1e-12,
            "PPR mismatch at LTI @{lti}: got={got:.15} want={want:.15}"
        );
    }
}

#[test]
fn monte_carlo_fingerprinting_convergence_and_incremental_hebbian_repair() {
    let build_graph = |mode: SpMode| -> SMemDB {
        let mut db = SMemDB::default();
        db.base_level = true;
        db.spreading = true;
        db.sp_mode = mode;
        db.sp_walks = 8_000;
        db.sp_continue = 0.8;
        db.sp_depth = 8;
        db.sp_limit = 10_000;
        db.sp_baseline = 1e-6;
        db.sp_edge_upd = true;
        db.sp_edge_factor = 0.5;

        for _ in 0..5 {
            db.new_lti();
        }
        db.write(5, &[(Sym::str("role"), LVal::Const(Sym::str("bridge")))], true, true);
        db.write(1, &[(Sym::Id(5), LVal::Lti(2))], true, true);
        db.write(
            2,
            &[
                (Sym::str("opt"), LVal::Lti(3)),
                (Sym::str("opt"), LVal::Lti(4)),
            ],
            true,
            true,
        );
        db.write(3, &[(Sym::str("kind"), LVal::Const(Sym::str("cand"))), (Sym::str("loop"), LVal::Lti(2))], true, true);
        db.write(4, &[(Sym::str("kind"), LVal::Const(Sym::str("cand")))], true, true);
        for e in &mut db.edges {
            if e.lti == 2 && e.val == LVal::Lti(3) {
                e.weight = 0.65;
            } else if e.lti == 2 && e.val == LVal::Lti(4) {
                e.weight = 0.35;
            }
        }
        db
    };

    let mut db_ppr = build_graph(SpMode::PprMatrix);
    let mut db_mc = build_graph(SpMode::MonteCarlo);
    let cue = [CueEl::exact(Sym::str("kind"), CueKind::Const(Sym::str("cand")), true)];

    for db in [&mut db_ppr, &mut db_mc] {
        db.sp_sync(&[(2, 10)], &|g| if g == 10 { 1 } else { 0 });
        db.calc_spread(&[1, 2, 3, 4, 5], &|_| None, None);
    }

    for lti in 1..=5 {
        let p_exact = db_ppr.spread_of(lti);
        let p_mc = db_mc.spread_of(lti);
        assert!(
            (p_exact - p_mc).abs() < 0.03,
            "MC fingerprint at @{lti} ({p_mc:.4}) must converge to exact PPR ({p_exact:.4})"
        );
    }
    db_mc.spread_prep(&cue, &|_| None);
    assert!(db_mc.spread_of(3) > db_mc.spread_of(4));
    assert_eq!(db_mc.query(&cue, &[], false), Some(3));

    let walkers_at_2 = db_mc
        .spread
        .mc_node_walkers
        .get(&2)
        .map(|s| s.len())
        .unwrap_or(0);
    assert!(
        walkers_at_2 > 2_000,
        "expected thousands of @1's random walks to pass through @2 and be indexed in mc_node_walkers, got {walkers_at_2}"
    );
    let untouched_walk_idx = db_mc.spread.mc_walks[&1]
        .iter()
        .position(|w| !w.contains(&2))
        .expect("some walks from @1 follow hyperedge attribute @5 without visiting @2");
    let untouched_before = db_mc.spread.mc_walks[&1][untouched_walk_idx].clone();

    // Hebbian edge updates on INTERMEDIATE node @2 -> @4 (NOT touching source @1)
    for dc in 1..=12 {
        db_mc.record_edge_upd(2, 4, 5.0, dc);
        db_ppr.record_edge_upd(2, 4, 5.0, dc);
    }
    db_mc.calc_spread(&[1, 2, 3, 4, 5], &|_| None, None);
    db_ppr.calc_spread(&[1, 2, 3, 4, 5], &|_| None, None);

    assert_eq!(db_mc.spread.mc_walks[&1][untouched_walk_idx], untouched_before);
    for lti in 1..=5 {
        assert!(
            (db_ppr.spread_of(lti) - db_mc.spread_of(lti)).abs() < 0.035,
            "post-Hebbian MC fingerprint at @{lti} ({:.4}) must track updated PPR ({:.4})",
            db_mc.spread_of(lti),
            db_ppr.spread_of(lti)
        );
    }
    db_mc.spread_prep(&cue, &|_| None);
    assert!(
        db_mc.spread_of(4) > db_mc.spread_of(3),
        "after Hebbian reinforcement of @2->@4, MC spread(@4)={} must exceed spread(@3)={}",
        db_mc.spread_of(4),
        db_mc.spread_of(3)
    );
    assert_eq!(db_mc.query(&cue, &[], false), Some(4));
}

#[cfg(feature = "wma")]
#[test]
fn end_to_end_wma_hebbian_hyperedge_spreading_agent() {
    let mut ag = Agent::new();
    run_cmd(&mut ag, "wma --set activation on");
    run_cmd(&mut ag, "smem --set learning on");
    run_cmd(&mut ag, "smem --set activation-mode base-level");
    run_cmd(&mut ag, "smem --set spreading-mode monte-carlo");
    run_cmd(&mut ag, "smem --set spreading-walks 2000");
    run_cmd(&mut ag, "smem --set spreading-wma-source on");
    run_cmd(&mut ag, "smem --set spreading-edge-updating on");
    run_cmd(&mut ag, "smem --set spreading-edge-update-factor 0.8");
    run_cmd(&mut ag, "smem --set spreading on");

    // Allocate <rel>=@1, <pa>=@2, <pb>=@3, <hub>=@4 in explicit clause order
    run_cmd(
        &mut ag,
        "smem --add {(<rel> ^name triggers) (<pa> ^kind plan ^label alpha) (<pb> ^kind plan ^label beta) (<hub> ^name context-hub ^<rel> <pa> ^<rel> <pb>)}",
    );

    run_cmd(
        &mut ag,
        r#"sp {init*fetch-hub
            (state <s> ^superstate nil ^smem.command <cmd> -^hub)
        -->
            (<cmd> ^query <q>)
            (<q> ^name context-hub)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {propose*keep-hub
            (state <s> ^superstate nil ^smem.result.retrieved <h> -^hub)
        -->
            (<s> ^operator <o> + =)
            (<o> ^name install-hub ^hub <h>)
        }"#,
    );
    // Step 1: capture <h>, <rel>, <a1>, <a2> on <s> and clear `<cmd> ^query <q>` so SMem drops
    // the i-supported retrieval WMEs; Step 2: assert fresh o-supported hyperedge WMEs
    // `(<h> ^<rel> <a1> ^<rel> <a2>)` and attend `(<h> ^<rel> <b2>)` across 3 cycles!
    run_cmd(
        &mut ag,
        r#"sp {apply*install-hub
            (state <s> ^operator <o> ^smem.command <cmd>)
            (<o> ^name install-hub ^hub <h>)
            (<cmd> ^query <q>)
            (<h> ^<rel> <a1> ^<rel> { > <a1> <a2> })
        -->
            (<cmd> ^query <q> -)
            (<s> ^hub <h> ^rel <rel> ^alpha <a1> ^beta <a2> ^step 0)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {propose*assert-osup-hyperedges
            (state <s> ^hub <h> ^step 0)
        -->
            (<s> ^operator <o> + =)
            (<o> ^name assert-osup)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {apply*assert-osup-hyperedges
            (state <s> ^operator.name assert-osup ^hub <h> ^rel <rel> ^alpha <a1> ^beta <a2>)
        -->
            (<h> ^<rel> <a1> ^<rel> <a2>)
            (<s> ^step 0 - ^step 1)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {propose*attend-beta
            (state <s> ^hub <h> ^rel <rel> ^beta <b2> ^step <st> < 4)
            (<h> ^<rel> <b2>)
        -->
            (<s> ^operator <o> + =)
            (<o> ^name attend ^target <b2> ^step <st>)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {apply*attend-beta
            (state <s> ^operator <o> ^hub <h> ^rel <rel> ^step <st>)
            (<o> ^name attend ^target <b2> ^step <st>)
            (<h> ^<rel> <b2>)
        -->
            (<s> ^step <st> - ^step (+ <st> 1))
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {propose*query-plan
            (state <s> ^step 4 ^smem.command <cmd> -^queried)
        -->
            (<s> ^operator <o> + =)
            (<o> ^name query-plan)
        }"#,
    );
    run_cmd(
        &mut ag,
        r#"sp {apply*query-plan
            (state <s> ^operator.name query-plan ^smem.command <cmd>)
        -->
            (<cmd> ^query <q>)
            (<q> ^kind plan)
            (<s> ^queried yes)
        }"#,
    );

    run_cmd(&mut ag, "run 8");
    let db = ag.k.smem();
    // Lookup LTI ids dynamically by `^name` / `^label` so clause ordering never obscures assertions
    let lti_with = |attr: &str, val: &str| -> u64 {
        db.edges
            .iter()
            .find(|e| e.attr == Sym::str(attr) && e.val == LVal::Const(Sym::str(val)))
            .map(|e| e.lti)
            .unwrap()
    };
    let rel_lti = lti_with("name", "triggers");
    let hub_lti = lti_with("name", "context-hub");
    let alpha_lti = lti_with("label", "alpha");
    let beta_lti = lti_with("label", "beta");

    // Note: in `apply*install-hub`, `<a1>` and `<a2>` are ordered by STI letter rank (`L2` < `L3`),
    // and `attend-beta` attended `<b2>` (`> <a1>`, i.e. the higher STI, which corresponds to `beta_lti`).
    let e_beta = db.edges.iter().find(|e| e.lti == hub_lti && e.val == LVal::Lti(beta_lti)).unwrap();
    let e_alpha = db.edges.iter().find(|e| e.lti == hub_lti && e.val == LVal::Lti(alpha_lti)).unwrap();
    assert!(
        e_beta.weight > e_alpha.weight,
        "WMA Hebbian update must boost hub->beta weight ({}) above hub->alpha ({})",
        e_beta.weight,
        e_alpha.weight
    );
    assert!(
        (e_beta.attr_weight + e_alpha.attr_weight) > (e_alpha.weight * 2.0),
        "WMA Hebbian update on hyperedge (L_hub ^L_rel L_beta) must also reinforce attr_weight to @{rel_lti} ({} + {})",
        e_beta.attr_weight,
        e_alpha.attr_weight
    );
    assert!(
        db.spread_of(beta_lti) > db.spread_of(alpha_lti),
        "Monte Carlo spread from WMA source @{hub_lti} must rank beta @{beta_lti} ({}) above alpha @{alpha_lti} ({})",
        db.spread_of(beta_lti),
        db.spread_of(alpha_lti)
    );
}

#[test]
#[ignore]
fn scale_benchmark_10k_ltis_50k_hyperedges() {
    use std::time::Instant;

    let n_nodes = 10_000u64;
    let n_rels = 64u64;
    let mut db = SMemDB::default();
    db.base_level = true;
    db.spreading = true;
    db.sp_mode = SpMode::MonteCarlo;
    db.sp_walks = 512;
    db.sp_continue = 0.85;
    db.sp_depth = 8;
    db.sp_edge_upd = true;
    db.sp_edge_factor = 0.95;

    let t0 = Instant::now();
    for _ in 0..n_nodes {
        db.new_lti();
    }
    for r in 1..=n_rels {
        db.write(r, &[(Sym::str("role"), LVal::Const(Sym::str("rel")))], false, true);
    }
    for u in (n_rels + 1)..=n_nodes {
        let r1 = 1 + (u % n_rels);
        let r2 = 1 + ((u * 7) % n_rels);
        let v1 = n_rels + 1 + ((u * 13 + 5) % (n_nodes - n_rels));
        let v2 = n_rels + 1 + ((u * 29 + 11) % (n_nodes - n_rels));
        let v3 = n_rels + 1 + ((u * 47 + 19) % (n_nodes - n_rels));
        db.write(
            u,
            &[
                (Sym::str("kind"), LVal::Const(Sym::str("entity"))),
                (Sym::str("bucket"), LVal::Const(Sym::int((u % 250) as i128))),
                (Sym::Id(r1), LVal::Lti(v1)),
                (Sym::Id(r2), LVal::Lti(v2)),
                (Sym::str("peer"), LVal::Lti(v3)),
            ],
            false,
            true,
        );
    }
    let build_ms = t0.elapsed().as_secs_f64() * 1e3;

    // 1. Hash-indexed selective query latency over 50k edges
    let t_q = Instant::now();
    let n_queries = 1_000usize;
    for i in 0..n_queries {
        let cue = [
            CueEl::exact(Sym::str("bucket"), CueKind::Const(Sym::int((i % 250) as i128)), true),
            CueEl::exact(Sym::str("kind"), CueKind::Const(Sym::str("entity")), true),
        ];
        let res = db.query(&cue, &[], false);
        assert!(res.is_some());
    }
    let query_us = t_q.elapsed().as_secs_f64() * 1e6 / (n_queries as f64);

    // 2. Activate 16 WM sources & compute Monte Carlo fingerprints + CSR ActiveFpCsr SpMV
    let wm_now: Vec<(u64, u64)> = (0..16u64).map(|k| ((k + 1) * 2, 1000 + k)).collect();
    db.sp_sync(&wm_now, &|g| n_rels + 1 + (g - 1000) * 17);
    let cue_spread = [CueEl::exact(Sym::str("bucket"), CueKind::Const(Sym::int(42)), true)];
    let t_mc_init = Instant::now();
    db.spread_prep(&cue_spread, &|_| None);
    let mc_init_ms = t_mc_init.elapsed().as_secs_f64() * 1e3;

    // 3. Incremental Hebbian hyperedge update + O(1) inverted-index suffix repair + CSR SpMV
    let t_repair = Instant::now();
    let n_repairs = 200usize;
    for step in 0..n_repairs {
        let pivot = n_rels + 1 + ((step as u64) * 17 % 272);
        let Some(target) = db.edges_of(pivot).into_iter().find_map(|e| e.val_lti()) else { continue };
        db.record_edge_upd(pivot, target, 2.0, (step + 1) as u64);
        db.spread_prep(&cue_spread, &|_| None);
    }
    let repair_us = t_repair.elapsed().as_secs_f64() * 1e6 / (n_repairs as f64);

    // 4. CSR Sparse Matrix PPR (`SpMode::PprMatrix`) across 16 WM sources
    db.sp_mode = SpMode::PprMatrix;
    let t_ppr = Instant::now();
    db.spread_prep(&cue_spread, &|_| None);
    let ppr_ms = t_ppr.elapsed().as_secs_f64() * 1e3;

    println!(
        "BENCH 10k LTIs / {} edges: build={build_ms:.2}ms | hash_query={query_us:.2}us | mc_16src_cold={mc_init_ms:.2}ms | mc_hebbian_repair+spmv={repair_us:.2}us | ppr_matrix_16src={ppr_ms:.2}ms",
        db.edges.len()
    );
}

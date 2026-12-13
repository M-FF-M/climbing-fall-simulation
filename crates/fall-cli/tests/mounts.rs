//! Check the shared host with a nearly unloaded horizontal rope. Each of its
//! two 1 m pieces contributes 0.01 kg at the eye, for exactly 1 kg in total.
use fall_runner::{FallRun, Frame, MAX_STEPS, Scenario};
use serde_json::{Value, json};

fn rig() -> Value {
    let fixed = |id, x| {
        json!({"id":id,"motion":"fixed","bare_mass_kg":0,
        "position_m":[x,0,0],"velocity_m_s":[0,0,0]})
    };
    let piece = json!({"rest_length_m":1,"end_mass_kg":[0.01,0.01]});
    json!({
        "format":"fall-scenario","version":2,"id":"mounts",
        "run":{"step_s":0.0001,"duration_s":0.06,"capture_interval_s":0.01,"force_average_s":0.005},
        "gravity_m_s2":[0,-10,0],"planes":[],
        "bodies":[fixed("belayer",-1),{"id":"eye","motion":"moving","bare_mass_kg":0.98,
            "position_m":[0,0,0],"velocity_m_s":[0,0,0]},fixed("climber",1)],
        "rope":{"rest_length_m":2,"density_kg_m":0.02,"slack_m":0,"guide_contact_length_m":null,
            "ends":[{"kind":"tied","body":"belayer"},{"kind":"tied","body":"climber"}],
            "guides":[{"body":"eye","initial_speed_m_s":0,"static_mu":0,"kinetic_mu":0,
                "sling":{"bolt_position_m":[0,0.2,0],"length_m":0.2}}],
            "mesh":{"policy":"fixed","nominal_piece_m":1,
                "nodes":[{"body":"belayer"},{"body":"eye"},{"body":"climber"}],"pieces":[piece,piece]},
            "material":{"model":"signed-sls","model_version":1,"initial_memory":"equilibrated",
                "compliance_per_N":0.001,"equilibrium_fraction":0.5,"relaxation_s":0.1,
                "axial_damping_N_s":0,"transverse_damping_N_s":0,"flexural_rigidity_N_m2":0}}
    })
}

fn run(input: Value) -> Vec<Frame> {
    let (mut session, first) =
        FallRun::start(serde_json::from_value(input).unwrap(), None).unwrap();
    let mut frames = vec![first];
    while session.running() {
        frames.extend(session.advance(MAX_STEPS, || false).unwrap().frames);
    }
    assert_eq!(
        session.status()["outcome"],
        "completed",
        "{}",
        session.status()
    );
    frames
}

fn body<'a>(frame: &'a Frame, id: &str) -> &'a Value {
    frame.bodies.iter().find(|b| b["id"] == id).unwrap()
}

fn tethered() -> Value {
    let mut scene = rig();
    scene["version"] = json!(5);
    scene["belayer_sling"] = json!({"bolt_position_m":[-1,-0.2,0],"length_m":0.223});
    let belayer = &mut scene["bodies"][0];
    belayer["motion"] = json!("moving");
    belayer["bare_mass_kg"] = json!(0.99);
    belayer["velocity_m_s"] = json!([0, 1, 0]);
    scene
}

#[test]
fn tether_catches_and_releases_the_same_harness() {
    let input: Scenario = serde_json::from_value(tethered()).unwrap();
    let mut rig = input.build().unwrap();
    let id = rig.belayer_sling.unwrap();
    let at = rig.route[0].1;
    assert_eq!(rig.world.sling(id).unwrap().ends[1], at);
    let mut caught = false;
    for step in 1..=600 {
        rig.world.step(0.0001, rig.gravity, |_| Ok(())).unwrap();
        let y = rig.world.attachment_state(at).unwrap().position_m.y;
        let load = rig.world.sling(id).unwrap().load;
        assert!(y <= 0.023 + 1e-10);
        if step == 100 {
            assert!(y > 0.009 && load.mean_tension_n == 0.0);
        }
        if load.mean_tension_n > 0.0 {
            assert!(load.impulse_on_a_n_s.y > 0.0);
            caught = true;
        }
        if step == 600 {
            assert!(caught && y < 0.02 && load.mean_tension_n == 0.0);
        }
    }
}

#[test]
fn recording_distinguishes_tether_from_draw() {
    let mut scene = tethered();
    scene["run"]["capture_interval_s"] = json!(0.0001);
    let (mut session, first) =
        FallRun::start(serde_json::from_value(scene).unwrap(), None).unwrap();
    let links = session.scene["attachments"].as_array().unwrap();
    assert_eq!(
        links
            .iter()
            .filter(|l| l["id"].as_str().unwrap().starts_with("thread:"))
            .count(),
        1
    );
    assert!(
        links
            .iter()
            .any(|l| l["from"] == json!(["body:belayer", "centre"])
                && l["to"] == json!(["sling:belayer", "finish"]))
    );
    let line = body(&first, "sling:belayer")["visibleState"]["segmentPositions"]
        .as_array()
        .unwrap();
    assert_eq!(
        line[0],
        body(&first, "bolt:belayer")["visibleState"]["position"]
    );
    assert_eq!(
        *line.last().unwrap(),
        body(&first, "body:belayer")["visibleState"]["position"]
    );
    assert!(
        line.iter()
            .any(|p| p[0].as_f64().unwrap() != -1.0 || p[2].as_f64().unwrap() != 0.0)
    );
    let mut event = false;
    let mut impulse = false;
    while session.running() {
        let batch = session.advance(MAX_STEPS, || false).unwrap();
        event |= batch
            .events
            .iter()
            .any(|e| e["id"] == "sling:belayer" && e["type"] == "sling.taut");
        for f in batch.frames {
            let load = &body(&f, "sling:belayer")["forces"];
            assert_eq!(
                load["current"],
                body(&f, "bolt:belayer")["forces"]["current"]
            );
            impulse |= load["impulseOnBolt_Ns"][1].as_f64().unwrap() > 0.0;
        }
    }
    assert!(event && impulse);
}

#[test]
fn preparation_is_outside_the_fall_clock_and_force_history() {
    let original: Value =
        serde_json::from_str(include_str!("../../../scenarios/staggered.v2.json")).unwrap();
    let release = |input: Value| {
        let (run, first) =
            FallRun::start(serde_json::from_value(input).unwrap(), Some(0.0)).unwrap();
        assert_eq!(first.time, 0.0);
        assert_eq!(run.status()["lastSolverTime_s"], 0.0);
        assert_eq!(run.status()["outcome"], "stopped");
        assert!(run.scene["events"].as_array().unwrap().is_empty());
        (run.status(), first)
    };
    let (old_status, old) = release(original.clone());
    assert!(old_status.get("settledBeforeRelease_s").is_none());
    let mut scene = original.clone();
    scene["run"]["settle_s"] = json!(0.005);
    let invalid: Scenario = serde_json::from_value(scene.clone()).unwrap();
    assert!(invalid.build().is_err());
    scene["version"] = json!(6);
    let (status, first) = release(scene.clone());
    assert_eq!(status["settledBeforeRelease_s"], 0.005);
    scene["run"]["capture_interval_s"] = json!(0.025);
    let (_, other) = release(scene);
    assert_eq!(first.bodies, other.bodies);
    assert_ne!(
        body(&old, "rope:0")["visibleState"],
        body(&first, "rope:0")["visibleState"]
    );
    for b in &first.bodies {
        if b["type"] == "point mass" {
            let prev = body(&old, b["id"].as_str().unwrap());
            assert_eq!(b["visibleState"], prev["visibleState"]);
            assert_eq!(b["runningMaxima"]["force"], 0.0);
            assert_eq!(b["forces"]["average"], 0.0);
        }
        if b["name"] == "sling" {
            assert_eq!(b["forces"]["current"], 0.0);
        }
    }
}

#[test]
fn reject_incompatible_tethers() {
    for (path, value) in [
        ("/version", json!(4)),
        ("/belayer_sling/length_m", json!(0.19)),
        ("/rope/ends/0/kind", json!("bare")),
        ("/bodies/0", rig()["bodies"][0].clone()),
    ] {
        let mut scene = tethered();
        *scene.pointer_mut(path).unwrap() = value;
        let input: Scenario = serde_json::from_value(scene).unwrap();
        assert!(input.build().is_err(), "{path}");
    }
}

#[test]
fn hanging_load_and_short_catch_survive_sparse_sampling() {
    for (length, expected) in [(0.2, 10.0), (0.25, 0.0)] {
        let mut scene = rig();
        scene["rope"]["guides"][0]["sling"]["length_m"] = json!(length);
        for frame in &run(scene)[1..] {
            let bolt = body(frame, "bolt:0");
            let sling = body(frame, "sling:0");
            assert_eq!(bolt["forces"]["current"], sling["forces"]["current"]);
            assert!((bolt["forces"]["average"].as_f64().unwrap() - expected).abs() < 1e-7);
        }
    }
    // The catch at about 22 ms occurs between frames. By 50 ms it has
    // left the 5 ms window, but the peak remains available.
    let mut scene = rig();
    scene["rope"]["guides"][0]["sling"]["length_m"] = json!(0.2025);
    scene["run"]["capture_interval_s"] = json!(0.025);
    let sparse = run(scene.clone());
    scene["run"]["capture_interval_s"] = json!(0.0001);
    let dense = run(scene);
    let peak = |f: &Frame| {
        body(f, "bolt:0")["runningMaxima"]["force"]
            .as_f64()
            .unwrap()
    };
    assert!(peak(&sparse[1]) > 40.0);
    assert_eq!(peak(&sparse[2]), peak(&dense[500]));
    assert!(
        body(&sparse[2], "bolt:0")["forces"]["average"]
            .as_f64()
            .unwrap()
            < 11.0
    );
    let impulse: f64 = dense[1..=250]
        .iter()
        .map(|f| {
            -body(f, "sling:0")["forces"]["impulseOnBolt_Ns"][1]
                .as_f64()
                .unwrap()
        })
        .sum();
    assert!((impulse - 0.25).abs() < 1e-5);
}

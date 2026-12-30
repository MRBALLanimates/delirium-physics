//! Headset play through OpenXR. Trigger: poke or drag him. Grip: shoot. Left stick: move. Right stick: turn.
//! A: reset him. B: slow motion on and off.
//! Both controllers can shoot; one at a time can drag. The flat panels are not shown in the headset.
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy_mod_openxr::{
    action_binding::{OxrSendActionBindings, OxrSuggestActionBinding}, action_set_attaching::OxrAttachActionSet,
    action_set_syncing::{OxrActionSetSyncSet, OxrSyncActionSet}, openxr_session_running, resources::OxrInstance,
    session::OxrSession,
};
use bevy_mod_xr::{camera::XrCamera, session::{XrSessionCreated, XrTracker, XrTrackingRoot, session_available}, spaces::XrSpace};

use super::{Grab, KICK, OursCam, Sim};

#[derive(Resource)]
struct Actions {
    set: openxr::ActionSet,
    aim: [openxr::Action<openxr::Posef>; 2],
    trigger: [openxr::Action<f32>; 2],
    grip: [openxr::Action<f32>; 2],
    stick: [openxr::Action<openxr::Vector2f>; 2],
    reset: openxr::Action<bool>,
    slow: openxr::Action<bool>,
}

#[derive(Component)]
struct Hand(usize);

/// A trigger pull in progress: which hand, how far along its ray he was touched, and whether it moved (drag, not poke).
struct Hold { hand: usize, dist: f32, start: Vec3, moved: bool }

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, create.run_if(session_available))
        .add_systems(OxrSendActionBindings, bind)
        .add_systems(XrSessionCreated, spawn)
        .add_systems(PreUpdate, sync.before(OxrActionSetSyncSet).run_if(openxr_session_running))
        .add_systems(Update, (cameras, play.run_if(openxr_session_running)));
}

const HANDS: [&str; 2] = ["left", "right"];

fn create(instance: Res<OxrInstance>, mut commands: Commands) {
    let set = instance.create_action_set("playroom", "Playroom", 0).expect("action set");
    macro_rules! both {
        ($name:literal) => {
            HANDS.map(|h| set.create_action(&format!("{h}_{}", $name), &format!("{h} {}", $name), &[]).expect("action"))
        };
    }
    let (aim, trigger, grip, stick) = (both!("aim"), both!("trigger"), both!("grip"), both!("stick"));
    let reset = set.create_action("reset", "Reset him", &[]).expect("action");
    let slow = set.create_action("slow", "Slow motion", &[]).expect("action");
    commands.insert_resource(Actions { set, aim, trigger, grip, stick, reset, slow });
}

fn bind(a: Res<Actions>, mut out: MessageWriter<OxrSuggestActionBinding>) {
    for (i, h) in HANDS.iter().enumerate() {
        for (action, input) in [(a.aim[i].as_raw(), "aim/pose"), (a.trigger[i].as_raw(), "trigger/value"),
                                (a.grip[i].as_raw(), "squeeze/value"), (a.stick[i].as_raw(), "thumbstick")] {
            out.write(OxrSuggestActionBinding {
                action,
                interaction_profile: "/interaction_profiles/oculus/touch_controller".into(),
                bindings: vec![format!("/user/hand/{h}/input/{input}").into()],
            });
        }
    }
    for (action, input) in [(a.reset.as_raw(), "a/click"), (a.slow.as_raw(), "b/click")] {
        out.write(OxrSuggestActionBinding {
            action,
            interaction_profile: "/interaction_profiles/oculus/touch_controller".into(),
            bindings: vec![format!("/user/hand/right/input/{input}").into()],
        });
    }
}

fn spawn(a: Res<Actions>, session: Res<OxrSession>, mut attach: MessageWriter<OxrAttachActionSet>, mut commands: Commands, mut done: Local<bool>) {
    attach.write(OxrAttachActionSet(a.set.clone()));
    // The room is Z-up and OpenXR is Y-up. Start 1.8 m back from him, facing him.
    if !*done {
        commands.spawn((XrTrackingRoot, Transform::from_xyz(0.0, -1.8, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
        *done = true;
    }
    for i in 0..2 {
        let space: XrSpace = session.create_action_space(&a.aim[i], openxr::Path::NULL, Isometry3d::IDENTITY).expect("aim space");
        commands.spawn((space, XrTracker, Hand(i), Transform::default(), Visibility::default()));
    }
}

fn sync(a: Res<Actions>, mut out: MessageWriter<OxrSyncActionSet>) {
    out.write(OxrSyncActionSet(a.set.clone()));
}

/// The eyes see the room's layers; the desktop camera has no screen to draw to here.
fn cameras(mut commands: Commands, eyes: Query<Entity, Added<XrCamera>>, mut flat: Query<&mut Camera, With<OursCam>>) {
    for e in &eyes {
        commands.entity(e).insert(RenderLayers::from_layers(&[0, 1]));
        for mut c in &mut flat {
            c.is_active = false;
        }
    }
}

fn play(mut sim: NonSendMut<Sim>, a: Res<Actions>, session: Res<OxrSession>, time: Res<Time>, hands: Query<(&Hand, &GlobalTransform)>,
        eyes: Query<&GlobalTransform, With<XrCamera>>, mut root: Query<&mut Transform, With<XrTrackingRoot>>,
        mut hold: Local<Option<Hold>>, mut was: Local<[[bool; 2]; 2]>, mut gizmos: Gizmos) {
    let value = |x: &openxr::Action<f32>| x.state(&session, openxr::Path::NULL).map_or(0.0, |s| s.current_state);
    let stick = |i: usize| a.stick[i].state(&session, openxr::Path::NULL).map_or(Vec2::ZERO, |s| Vec2::new(s.current_state.x, s.current_state.y));

    let pressed = |x: &openxr::Action<bool>| x.state(&session, openxr::Path::NULL).is_ok_and(|s| s.current_state && s.changed_since_last_sync);
    if pressed(&a.reset) {
        (sim.grab, *hold) = (None, None);
        sim.button("RESET pose");
    }
    if pressed(&a.slow) {
        sim.speed = if sim.speed < 1.0 { 1.0 } else { 0.25 };
    }

    let head = eyes.iter().next().map(|g| g.translation());
    if let (Ok(mut root), Some(head)) = (root.single_mut(), head) {
        sim.eye = head;
        let fwd = eyes.iter().next().map_or(Vec3::Y, |g| *g.forward()).with_z(0.0).normalize_or(Vec3::Y);
        let mv = stick(0);
        if mv.length() > 0.2 {
            root.translation += (fwd * mv.y + fwd.cross(Vec3::Z) * mv.x) * 1.5 * time.delta_secs();
        }
        let turn = stick(1).x;
        if turn.abs() > 0.2 {
            root.rotate_around(head, Quat::from_rotation_z(-turn * 1.6 * time.delta_secs()));
        }
    }

    for (hand, g) in &hands {
        let i = hand.0;
        let (from, dir) = (g.translation(), *g.forward());
        gizmos.line(from, from + dir * 3.0, Color::srgb(0.2, 0.6, 1.0));
        let (trig, grip) = (value(&a.trigger[i]) > 0.6, value(&a.grip[i]) > 0.6);
        let [had_trig, had_grip] = was[i];
        was[i] = [trig, grip];

        if grip && !had_grip {
            (sim.gun.wait, sim.gun.kick) = (sim.gun_stats().0 / 1000.0, KICK[sim.weapon]);
            sim.fire_from(from, dir, false);
        }
        if trig && !had_trig && hold.is_none() {
            if let Some((part, hit, _)) = sim.agent.doll.probe(&sim.build, from, from + dir * 50.0) {
                if let Some(f) = { let f = sim.agent.doll.frames().nth(part); f } {
                    let local = f.rotation.inverse() * (hit - f.translation);
                    sim.grab = Some(Grab { part, local, plane: (hit, -dir), target: hit, press: (Vec2::ZERO, dir, hit), pulling: false });
                    *hold = Some(Hold { hand: i, dist: hit.distance(from), start: hit, moved: false });
                }
            }
        }
        if let Some(h) = hold.as_mut().filter(|h| h.hand == i) {
            if trig {
                let target = from + dir * h.dist;
                h.moved |= target.distance(h.start) > 0.08;
                if let Some(grab) = sim.grab.as_mut() {
                    grab.target = target;
                    grab.pulling = h.moved;
                }
            } else {
                if let Some(grab) = sim.grab.take().filter(|_| !h.moved) {
                    sim.poke(grab.part, grab.press.2, grab.press.1);
                }
                *hold = None;
            }
        }
    }
}

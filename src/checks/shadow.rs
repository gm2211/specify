//! Offline replay only. Input describes a simulated trust boundary, never a gate verdict.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: u32,
    requirement: String,
    claims: Vec<Claim>,
}

#[derive(Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Claim {
    id: String,
    target: String,
    property: String,
    callers: Vec<String>,
    all_callers: bool,
    domain: String,
    semantics: String,
    method: String,
    tool: String,
    options: Vec<String>,
    build: String,
    dependencies: String,
    harness: String,
    requires: Vec<String>,
    trust: Vec<String>,
    negative: String,
}

fn distinct(values: &[String]) -> bool {
    let mut seen = HashSet::new();
    values
        .iter()
        .all(|v| !v.trim().is_empty() && seen.insert(v))
}

impl Claim {
    fn valid(&self) -> bool {
        let Some((tool, pin)) = self.tool.split_once('@') else {
            return false;
        };
        matches!(
            (tool, self.method.as_str()),
            ("kani", "exhaustive") | ("verus", "deductive")
        ) && !pin.trim().is_empty()
            && [
                &self.id,
                &self.target,
                &self.property,
                &self.domain,
                &self.semantics,
                &self.build,
                &self.dependencies,
                &self.harness,
                &self.negative,
            ]
            .iter()
            .all(|s| !s.trim().is_empty())
            && !self.callers.is_empty()
            && distinct(&self.callers)
            && distinct(&self.requires)
            && self.trust.is_empty()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Run {
    version: u32,
    requirement: String,
    tree: String,
    run_id: String,
    isolated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provenance: Option<Provenance>,
    observations: Vec<Observation>,
}

/// Run-level facts a live adapter must establish before admission. Still only claimed by the file.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Provenance {
    output_isolated: bool,
    protected: bool,
    assumptions_discharged: bool,
    tree: String,
    dependencies: String,
    toolchain: String,
    inventory: String,
    corpus: Corpus,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Corpus {
    locked_control: bool,
    mutation: bool,
    repair: bool,
}

/// Digests one property's observation was captured against.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    tree: String,
    dependencies: String,
    toolchain: String,
    inventory: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Observation {
    claim: Claim,
    tree: String,
    run_id: String,
    subject: String,
    status: String,
    complete: bool,
    reachable: bool,
    domain_checked: bool,
    inventory_checked: bool,
    unwinding: bool,
    contradiction: bool,
    control: Control,
    replay: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    binding: Option<Binding>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Control {
    id: String,
    property: String,
    kind: String,
    isolated: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
enum Status {
    Satisfied,
    Inconclusive,
    Violated,
}

#[derive(Clone, Copy, Serialize)]
struct Decision {
    status: Status,
    reason: &'static str,
}

fn unknown(reason: &'static str) -> Decision {
    Decision {
        status: Status::Inconclusive,
        reason,
    }
}

fn assess(c: &Claim, r: &Run, o: &Observation) -> Decision {
    if &o.claim != c || o.tree != r.tree || o.run_id != r.run_id || o.replay.trim().is_empty() {
        return unknown("binding");
    }
    if o.subject != "production" {
        return unknown("subject");
    }
    if o.contradiction {
        return unknown("contradiction");
    }
    if o.status == "counterexample" {
        return Decision {
            status: Status::Violated,
            reason: "counterexample",
        };
    }
    if o.status != "proved" || !o.complete {
        return unknown("incomplete");
    }
    if !o.reachable || !o.domain_checked {
        return unknown("domain");
    }
    if c.all_callers && !o.inventory_checked {
        return unknown("callers");
    }
    if c.method == "exhaustive" && !o.unwinding {
        return unknown("unwind");
    }
    let n = &o.control;
    if !n.isolated || n.kind != "counterexample" || n.property != c.property || n.id != c.negative {
        return unknown("control");
    }
    Decision {
        status: Status::Satisfied,
        reason: "satisfied",
    }
}

/// Reasons a claim cannot yet earn live proof credit. Empty only when every admission
/// requirement holds. Credit stays disabled regardless.
fn blockers(r: &Run, o: Option<&&Observation>, d: Decision) -> Vec<&'static str> {
    let mut out = Vec::new();
    let Some(p) = &r.provenance else {
        return vec!["provenance"];
    };
    let filled = |v: &[&String]| v.iter().all(|s| !s.trim().is_empty());
    if !p.output_isolated {
        out.push("output");
    }
    if !p.protected {
        out.push("protected");
    }
    if !p.assumptions_discharged {
        out.push("assumptions");
    }
    if !(p.corpus.locked_control && p.corpus.mutation && p.corpus.repair) {
        out.push("corpus");
    }
    let bound = filled(&[&p.tree, &p.dependencies, &p.toolchain, &p.inventory])
        && p.tree == r.tree
        && o.and_then(|o| o.binding.as_ref()).is_some_and(|b| {
            b.tree == p.tree
                && b.dependencies == p.dependencies
                && b.toolchain == p.toolchain
                && b.inventory == p.inventory
        });
    if !bound {
        out.push("binding");
    }
    if d.status != Status::Satisfied {
        out.push("decision");
    }
    out
}

fn evaluate(p: &Policy, r: &Run) -> Result<Value, String> {
    let mut ids = HashMap::new();
    if p.version != 1
        || r.version != 1
        || !p
            .requirement
            .split_once('@')
            .is_some_and(|(id, v)| !id.trim().is_empty() && !v.trim().is_empty())
        || p.claims.is_empty()
        || p.claims
            .iter()
            .enumerate()
            .any(|(i, c)| !c.valid() || ids.insert(&c.id, i).is_some())
    {
        return Err("Expected version 1 and a nonempty policy with unique, supported claims and a versioned requirement".into());
    }
    let mut observations = HashMap::new();
    let inventory = r
        .observations
        .iter()
        .all(|o| ids.contains_key(&o.claim.id) && observations.insert(&o.claim.id, o).is_none());
    let intact = r.requirement == p.requirement
        && r.isolated
        && !r.tree.trim().is_empty()
        && !r.run_id.trim().is_empty();
    let mut decisions = Vec::new();
    let mut dependents = vec![vec![]; p.claims.len()];
    let mut pending = vec![0; p.claims.len()];
    let mut ready = Vec::new();
    for (i, c) in p.claims.iter().enumerate() {
        let d = if !intact {
            unknown("integrity")
        } else if !inventory {
            unknown("inventory")
        } else {
            observations
                .get(&c.id)
                .map_or(unknown("inventory"), |o| assess(c, r, o))
        };
        decisions.push(d);
        if d.status != Status::Satisfied {
            continue;
        }
        pending[i] = c.requires.len();
        if pending[i] == 0 {
            ready.push(i)
        }
        for id in &c.requires {
            if let Some(&j) = ids.get(id) {
                let premise = &p.claims[j];
                if premise.domain == c.domain
                    && premise.semantics == c.semantics
                    && premise.build == c.build
                    && premise.dependencies == c.dependencies
                {
                    dependents[j].push(i);
                }
            }
        }
    }
    // Only grounded successes release their dependents. Cycles and missing edges stay pending.
    while let Some(i) = ready.pop() {
        for &j in &dependents[i] {
            pending[j] -= 1;
            if pending[j] == 0 {
                ready.push(j)
            }
        }
    }
    let mut status = Status::Satisfied;
    let mut eligible = intact && inventory;
    let claims: Vec<_> = p
        .claims
        .iter()
        .zip(decisions)
        .zip(pending)
        .map(|((c, d), left)| {
            let result = if left > 0 { unknown("premise") } else { d };
            status = status.max(result.status);
            let why = blockers(r, observations.get(&c.id), result);
            eligible &= why.is_empty();
            json!({"id":c.id,"status":result.status,"reason":result.reason,"scope":c,"admission":{"eligible":why.is_empty(),"blockers":why}})
        })
        .collect();
    Ok(
        json!({"mode":"shadow","trust":"simulated","proofCredit":false,"requirement":p.requirement,"runId":r.run_id,"tree":r.tree,"status":status,"admission":{"eligible":eligible,"creditEnabled":false},"claims":claims}),
    )
}

fn load<T: DeserializeOwned + Serialize>(options: &Value, key: &str) -> Result<T, String> {
    let path = options[key]
        .as_str()
        .ok_or_else(|| format!("Missing --{key}"))?;
    let data = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    // Deserialize directly first to reject duplicate fields. Serde also accepts
    // positional arrays for structs, which are not part of the JSON protocol.
    let decoded: T = serde_json::from_slice(&data).map_err(|e| format!("{path}: {e}"))?;
    let input: Value = serde_json::from_slice(&data).map_err(|e| format!("{path}: {e}"))?;
    if input != serde_json::to_value(&decoded).map_err(|e| e.to_string())? {
        return Err(format!("{path}: expected named JSON fields"));
    }
    Ok(decoded)
}

pub(crate) fn run(options: &Value) -> Result<(Value, i32), String> {
    Ok((
        evaluate(&load(options, "policy-file")?, &load(options, "input")?)?,
        0,
    ))
}

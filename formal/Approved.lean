-- Reviewed challenge for the verdict. Changes require an OpenSpec proposal.
namespace Verdict

def valid (checks : List Bool) : Prop :=
  checks.length > 0 ∧ checks.count true = checks.length

theorem valid_iff (checks : List Bool) :
    valid checks ↔ checks ≠ [] ∧ ∀ result ∈ checks, result = true := by
  simp [valid, List.count_eq_length, List.length_pos_iff]

theorem exists_valid : ∃ checks, valid checks := ⟨[true, true], by simp [valid]⟩

end Verdict

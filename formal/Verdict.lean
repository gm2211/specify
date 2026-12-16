namespace Verdict

-- Check the meaning of the two counts supplied to the executable verdict
-- for arbitrary finite lists, beyond the three-step Quint model.
def valid (checks : List Bool) : Prop :=
  checks.length > 0 ∧ checks.count true = checks.length

theorem valid_iff (checks : List Bool) :
    valid checks ↔ checks ≠ [] ∧ ∀ result ∈ checks, result = true := by
  simp [valid, List.count_eq_length, List.length_pos_iff]

theorem exists_valid : ∃ checks, valid checks := by
  exact ⟨[true], by simp [valid]⟩

end Verdict

function LowerClamp(x: int): int {
  if x < 0 then 0 else x
}

lemma LowerBound(x: int)
  ensures 0 <= (if x < 0 then 0 else x)
{
}

/** true se la versione `a` è più recente di `b` (es. "0.5.0" > "0.4.0-beta.1"; a parità, la finale batte la beta). */
export function isNewer(a: string, b: string): boolean {
  const parse = (v: string) => {
    const [main, pre = ""] = v.trim().replace(/^v/, "").split("-", 2);
    const nums = main.split(".").map((n) => parseInt(n, 10) || 0);
    while (nums.length < 3) nums.push(0);
    return { nums, pre };
  };
  const x = parse(a), y = parse(b);
  for (let i = 0; i < 3; i++) if (x.nums[i] !== y.nums[i]) return x.nums[i] > y.nums[i];
  if (x.pre === y.pre) return false;
  if (!x.pre) return true;
  if (!y.pre) return false;
  return x.pre.localeCompare(y.pre, undefined, { numeric: true }) > 0;
}

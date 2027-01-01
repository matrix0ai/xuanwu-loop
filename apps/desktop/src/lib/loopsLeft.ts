/** RFC 0013: the Loop field counts down. A run in progress (or blocked) still counts. */
export interface LoopCount {
  status: string;
  maxLoops?: number;
  loopsUsed?: number;
  every?: string;
}

const current = (task: LoopCount) => (task.status === "running" || task.status === "blocked" ? 1 : 0);

/** Runs left, or `undefined` for a schedule with no limit. */
export function loopsLeft(task: LoopCount): number | undefined {
  if (task.maxLoops === undefined && task.every) return undefined;
  return Math.max(0, (task.maxLoops ?? 1) - (task.loopsUsed ?? 0) + current(task));
}

/** The `maxLoops` that leaves `left` runs. */
export function maxLoopsFor(task: LoopCount, left: number): number {
  return Math.max(1, (task.loopsUsed ?? 0) - current(task) + left);
}

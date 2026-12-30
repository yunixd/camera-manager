type Job = () => Promise<unknown>;

/**
 * Runs jobs one at a time, newest first, because the camera handles one request
 * at a time and what was just scrolled into view matters most.
 */
export function createQueue() {
  const waiting: Job[] = [];
  let running = false;

  async function run() {
    if (running) return;
    running = true;
    for (let job = waiting.pop(); job; job = waiting.pop()) {
      // A failed job reports its own error; the queue carries on
      await job().catch(() => {});
    }
    running = false;
  }

  return {
    /** Returns a function that withdraws the job if it has not started. */
    add(job: Job): () => void {
      waiting.push(job);
      void run();
      return () => {
        const at = waiting.indexOf(job);
        if (at >= 0) waiting.splice(at, 1);
      };
    },
  };
}

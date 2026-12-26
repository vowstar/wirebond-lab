// GitHub-hosted runners provide one fresh VM per job. Monitor the whole VM
// so detached build tools and the cache post-step count towards the budget.
const fs = require("node:fs");
const os = require("node:os");
const {execFileSync, spawn} = require("node:child_process");
const win = process.platform === "win32";
const MiB = 1024 ** 2;
const read = (cmd, args) => execFileSync(cmd, args, {encoding:"utf8", timeout:5000});

function pressure() {
  let free = os.freemem(), stalled = 0;
  if (process.platform === "linux") {
    free = Number(fs.readFileSync("/proc/meminfo","utf8").match(/MemAvailable:\s+(\d+)/)[1]) * 1024;
    if (fs.existsSync("/proc/pressure/memory")) {
      stalled = Number(fs.readFileSync("/proc/pressure/memory","utf8").match(/full avg10=([\d.]+)/)[1]);
    }
  } else if (process.platform === "darwin") {
    const vm = read("vm_stat", []);
    const page = Number(vm.match(/page size of (\d+)/)[1]);
    free = page * ["free","inactive","speculative"].reduce((n,key) =>
      n + Number(vm.match(new RegExp("Pages " + key + ": +([0-9]+)"))[1]), 0);
  }
  if (!Number.isFinite(free + stalled)) throw Error("Memory counters unavailable");
  return {available: Math.floor(free / MiB), stalled};
}

function unixTasks() {
  return read("ps", ["-axo","pid=,ppid=,comm="]).trim().split("\n").map(line => {
    const [pid, parent, ...name] = line.trim().split(/\s+/);
    return {pid:Number(pid), parent:Number(parent), name:name.join(" ")};
  });
}

function workerPid() {
  const ids = win
    ? read("powershell",["-NoProfile","-Command","(Get-Process -Name Runner.Worker).Id"]).trim().split(/\s+/).map(Number)
    : unixTasks().filter(t => t.name.endsWith("Runner.Worker")).map(t => t.pid);
  if (ids.length !== 1 || !(ids[0] > 1)) throw Error("Expected a dedicated Actions worker");
  return ids[0];
}

function stop(worker, reason) {
  fs.writeSync(2, reason + "\n");
  if (win) read("taskkill", ["/T","/F","/PID",String(worker)]);
  else {
    const tasks = unixTasks();
    function kill(pid) {
      if (pid === process.pid) return;
      for (const t of tasks) if (t.parent === pid) kill(t.pid);
      try { process.kill(pid,"SIGKILL"); } catch {}
    }
    kill(worker);
  }
  process.exit(1);
}

if (process.argv[2] === "watch") {
  const worker = workerPid();
  const {available, stalled} = pressure();
  const reserve = Math.max(768, Math.ceil(os.totalmem() * 0.12 / MiB));
  const budget = available - reserve;
  if (budget < 1024 || stalled > 5) throw Error("Insufficient free memory to start");
  setInterval(() => {
    try { process.kill(worker, 0); } catch { process.exit(0); }
    try {
      const now = pressure();
      const used = available - now.available;
      if (used >= budget || now.stalled > 5)
        stop(worker, `Memory guard stopped job: delta ${used}/${budget} MiB, free ${now.available} MiB, full PSI ${now.stalled}%`);
    } catch (err) { stop(worker, String(err)); }
  }, 500);
  process.send(`Memory guard active for worker ${worker}, budget ${budget} MiB, reserve ${reserve} MiB`);
} else {
  if (process.argv[2] !== "github-hosted") throw Error("Requires a dedicated hosted runner");
  const log = fs.openSync(process.env.GITHUB_STEP_SUMMARY, "a");
  const child = spawn(process.execPath, [__filename, "watch"], {
    detached:true, windowsHide:true, stdio:["ignore", log, log, "ipc"]
  });
  child.once("exit", () => { throw Error("Guard failed to start, see step summary"); });
  child.once("message", status => {
    console.log(status);
    child.removeAllListeners("exit");
    child.disconnect();
    child.unref();
  });
}

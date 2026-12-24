# The outside world on one computer

## User intent

Saurav asked for a local stand-in for everything Nessa talks to, so that every
part can be tried on one computer, with settings to change while it runs
(project thread, 2026-12-24). Nothing reaches a real account and nothing costs
money.

`verification/eval/outside/run.ts` is that outside world as one program: rented
machines at Boat, Modal and Lambda, GitHub, OpenAI's voice, the price list, and
mock coding agents. `pnpm local` in nessa-pages starts it beside the cloud, and
owns the settings and the page that changes them. Delays, failures and lost
answers are not made here: `pnpm local` puts a front before every address that
makes them, so the stand-ins only know how the real service behaves when it
works.

The three clouds are one primitive, a pretend machine
(`outside/machines.ts`): a folder, a start delay, an end, and whatever runs in
it. Each cloud is a face over it that speaks that cloud's own calls. A new
cloud needs a face, not another pretend machine.

## Requirements

- **STANDIN-001**: A pretend machine is starting, then ready, then stopping, then gone, after the seconds the settings gave when it was made and stopped, and one with a lifetime ends by itself. No more run than the settings allow, across all three clouds, and a refused start makes nothing. Machines survive a restart of the program.
  Required scenarios: machine-life
- **STANDIN-002**: A command runs in the machine's own folder with the given input, ends at its time limit, and its kept output says when it was cut. Everything a machine still runs, jobs in the background included, ends with the machine.
  Required scenarios: ends-what-it-ran, ends-by-itself, time-limit
- **STANDIN-003**: The price list is the released one with the prices the settings change. What the machines would have cost is counted from it, and machines without a price are counted apart.
  Required scenarios: changed-prices
- **STANDIN-004**: Modal's stand-in takes the place of the program that runs Modal's client. It refuses a wrong key, gives the same machine for the same name, and answers a full account the way Modal does.
  Required scenarios: modal-calls
- **STANDIN-005**: Lambda's stand-in answers its web API, and its machines are reached through the stand-in `ssh`. An address outside Lambda's pretend network goes to the real `ssh`. Like every stand-in that runs commands or signs people in, it refuses a request that another website or another name for this computer sent.
  Required scenarios: lambda-calls
- **STANDIN-006**: GitHub's stand-in has the page that approves a computer and the page that installs the app, gives codes that work once, and signs the events it sends to the website.
  Required scenarios: github-installs-and-sends
- **STANDIN-007**: Voice opens one call for each secret, for a minute. Words given to the program are heard in every open call, and are answered with the tool call the real voice would make, or the one that is asked for, if the call offered it.
  Required scenarios: voice-call
- **STANDIN-008**: A real gateway started with this environment connects all three clouds, GitHub and voice with the keys the program shows and refuses others, talks to an agent in a voice call, runs a command on a machine of each cloud, is told when no machine is left, and gives every machine back.
  Required scenarios: gateway-uses-the-outside-world
  Tier: pr
- **STANDIN-009**: The machines that run whole agents are Boat's too. Nessa makes one only after Boat is connected on the stand-in page, an agent works on one only with a key saved for it (any made-up one), and Nessa is refused when the settings leave no room. The settings for the most at once, the time to start and to stop, and Boat's delay and "away" change them while everything runs. They are listed with the rented machines and can be stopped from here; Nessa starts a stopped one again with its files. The agents in them are the ones this program gives the gateway, and reach the same stand-ins. One click has a mock agent start a thread on a new machine, or say why Nessa refused. The mock agents' folder is a git project of its own, and a folder of this program is never taken for part of a git project around it.
  Required scenarios: boxes-follow-the-settings, boxes-stay-over-a-restart, an-agent-asks-for-a-machine, agents-live-on-pretend-machines
  Tier: pr

## Verification

- `node --test verification/eval/outside/*.test.ts`: STANDIN-001 to STANDIN-007,
  and the settings and restarts of STANDIN-009.
- `verification/eval/desktop/stories/gateway-uses-the-outside-world.ts`: STANDIN-008.
- `verification/eval/desktop/stories/agents-live-on-pretend-machines.ts`:
  STANDIN-009 against a real gateway.
- `crates/nessa-gateway-machines/tests/local_box_host.rs`: the waits and the
  limit the settings write for the machines that run agents.
- The compute stories in `verification/eval/desktop/stories` rent from the same
  Lambda stand-in.

## Limits

- Commands run on this computer as the person who started it. They start in the
  machine's folder and get its `HOME`, but are not kept inside it.
- On a Mac, a job that outlives the command that started it is not ended with
  its machine. Plain commands are.
- A restart of the program forgets the sign-ins at Boat and GitHub, so both have
  to be connected again. The machines stay.
- Voice carries text and no sound.
- The machines that run whole agents are the gateway's `LocalBoxHost`, a folder
  each. "Most at once" counts them apart from the rented ones. They have no
  price here, and Boat's share of failed or lost answers does not reach them.
  Their Mac replacements for Linux tools were not tried on a Mac.
- The Nessa window in a browser cannot move a project to such a machine, as it
  only connects to its own gateway. The desktop app can. A thread that an agent
  starts there works in both.
- With real agents, those machines have no agent signed in.
- Agent37 has no stand-in here, and connecting it with a real key reaches the
  real service.
- What only a team's own server uses, such as AWS and a company's sign-in, has
  its stand-ins in `verification/eval/enterprise`.

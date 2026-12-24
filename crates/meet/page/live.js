const at = id => document.getElementById(id);
const put = (id, text) => { if (at(id).textContent !== String(text)) at(id).textContent = text; };
let misses = 0;

function row(lobby) {
	const li = document.createElement("li");
	const add = (tag, text) => li.append(Object.assign(document.createElement(tag), { textContent: text }));
	add("b", lobby.name);
	if (lobby.locked) add("span", "Password");
	add("span", lobby.started ? `${lobby.people} ${lobby.people === 1 ? "person" : "people"}` : `${lobby.people} of ${lobby.places} people`);
	if (lobby.over) add("span", "Finished");
	add("span", `Version ${lobby.version}`);
	return li;
}

function fill(id, lobbies, none) {
	const text = JSON.stringify(lobbies);
	if (at(id).dataset.shown === text) return;
	at(id).dataset.shown = text;
	const empty = Object.assign(document.createElement("li"), { className: "none", textContent: none });
	at(id).replaceChildren(...(lobbies.length ? lobbies.map(row) : [empty]));
}

function state(kind, text) {
	at("state").className = kind;
	put("state", text);
}

let looking = false;

async function look() {
	if (!document.hidden && !looking) {
		looking = true;
		try {
			const answer = await fetch("live.json", { cache: "no-cache", signal: AbortSignal.timeout(5000) });
			if (!answer.ok) throw new Error(answer.status);
			const now = await answer.json();
			misses = 0;
			state("live", "Live");
			put("people", now.waiting + now.playing);
			put("playing", now.playing);
			put("waiting", now.waiting);
			for (const [id, count] of Object.entries(now.finished)) put(id, count);
			put("lobbies", now.lobbies);
			put("battles", now.battles);
			fill("open", now.list.filter(l => !l.started), "No lobbies right now. Host one and it shows up here");
			fill("fights", now.list.filter(l => l.started), "No online battles right now");
		} catch {
			misses += 1;
			if (misses > 1) {
				state("off", "Not answering");
				["people", "playing", "waiting", "today", "week", "month", "all"].forEach(id => put(id, "-"));
				["lobbies", "battles"].forEach(id => put(id, ""));
				["open", "fights"].forEach(id => fill(id, [], "The online service isn't answering. This page keeps trying"));
			}
		}
		looking = false;
	}
}

async function mark() {
	const answers = await Promise.all(["./", "live.css", "live.js"].map(file => fetch(file, { method: "HEAD", cache: "no-store", signal: AbortSignal.timeout(5000) })));
	return answers.every(a => a.ok && a.headers.get("etag")) ? answers.map(a => a.headers.get("etag")).join() : "";
}

let page = "";

async function renew() {
	const now = await mark().catch(() => "");
	if (now && page && now !== page) return location.reload();
	page = now || page;
	setTimeout(renew, 30000);
}

look();
setInterval(look, 2000);
document.addEventListener("visibilitychange", look);
renew();

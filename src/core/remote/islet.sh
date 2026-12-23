#!/bin/sh
# Keeps this Minecraft server running. Written by the Islet launcher; it
# replaces this file on every upload.
#
#   sh islet.sh start | stop | restart | status
#   sh islet.sh cmd TEXT      type TEXT into the server console
#   sh islet.sh log [LINES]   the end of the console log
#   sh islet.sh backup        a copy of the world in backups/
#   sh islet.sh set-prop KEY VALUE | memory MB | schedule AUTOSTART BACKUP
#   sh islet.sh setup         install Java, start now and at boot, back up nightly
cd "${ISLET_HOME:-$(dirname "$0")}" || exit 1
HERE=$(pwd)
mkdir -p .islet logs backups
chmod 700 .islet 2>/dev/null || true
PID=.islet/server.pid
IN=.islet/console.in
LOG=logs/islet-console.log
KEEP=$(cat .islet/keep 2>/dev/null || echo 7)

# Whether the server started as process $1, or a program it started, still
# runs. Ended ones that nobody has collected yet, as in some containers, are
# not running any more.
alive() {
	kill -s 0 -- "-$1" 2>/dev/null || return 1
	[ -r /proc/self/stat ] || return 0
	for stat in /proc/[0-9]*/stat; do
		read -r line 2>/dev/null < "$stat" || continue
		# "12 (name) S 1 12 ...": state, parent, group. A name can hold anything.
		rest=${line##*) }
		state=${rest%% *}
		rest=${rest#* }
		rest=${rest#* }
		if [ "${rest%% *}" = "$1" ] && [ "$state" != Z ] && [ "$state" != X ]; then return 0; fi
	done
	return 1
}

running() { [ -f "$PID" ] && alive "$(cat "$PID")"; }

# The console reads a named pipe that the server's own process holds open
# for writing too, so it never sees the end of its input. Opened both ways here
# as well: that doesn't wait for a server which no longer reads. Neither does
# this, when the pipe is full.
send() {
	running && [ -p "$IN" ] || return 1
	printf '%s\n' "$1" 1<> "$IN" &
	typed=$!
	(sleep 5; kill -s KILL "$typed") >/dev/null 2>&1 9>&- &
	guard=$!
	wait "$typed"
	typed=$?
	# `resume` has it ignore the others.
	kill -s KILL "$guard" 2>/dev/null
	return $typed
}

# The world's folder, read the way the server reads server.properties.
level() {
	name=$(sed -n 's/^[[:space:]]*level-name[[:space:]]*[=:][[:space:]]*//p' server.properties 2>/dev/null | tail -n 1 | tr -d '\r')
	# Older servers write "\u4E16" for anything but ASCII.
	case "$name" in *\\*) name=$(printf '%s\n' "$name" | LC_ALL=C awk '
		function hex(s,  i, n) { for (i = 1; i <= 4; i++) n = n * 16 + index("0123456789abcdef", tolower(substr(s, i, 1))) - 1; return n }
		function utf8(n) {
			if (n < 128) return sprintf("%c", n)
			if (n < 2048) return sprintf("%c%c", 192 + int(n / 64), 128 + n % 64)
			return sprintf("%c%c%c", 224 + int(n / 4096), 128 + int(n / 64) % 64, 128 + n % 64)
		}
		{
			out = ""
			while ((at = index($0, "\\")) > 0) {
				out = out substr($0, 1, at - 1)
				if (substr($0, at + 1, 1) == "u") { out = out utf8(hex(substr($0, at + 2, 4))); $0 = substr($0, at + 6) }
				else { out = out substr($0, at + 1, 1); $0 = substr($0, at + 2) }
			}
			print out $0
		}') ;;
	esac
	printf '%s\n' "${name:-world}"
}

start() {
	if running; then echo running; return 0; fi
	if [ -f .islet/switching ] && [ -z "$ISLET_SWITCH" ]; then
		# An upload was cut off, as by a power cut. This puts the old server
		# back, or keeps the new one if that had started already.
		task=$(cat .islet/switching)
		case "$task" in
			''|*[!0-9a-f]*) ;;
			*) sh ".islet/deploy-$task/worker" recover </dev/null >&2 && [ ! -f .islet/switching ] && exec sh "$HERE/islet.sh" start ;;
		esac
		echo "an upload was interrupted; upload the server again" >&2
		return 1
	fi
	[ -f start.sh ] || { echo "start.sh is missing" >&2; return 1; }
	rm -f "$IN" "$PID" && mkfifo -m 600 "$IN" || return 1
	[ -x java/bin/java ] && JAVA="$HERE/java/bin/java" && export JAVA
	[ -f "$LOG" ] && mv -f "$LOG" "$LOG.1"
	# It notes its process group before it runs anything: a server that
	# couldn't be found again, as on a full disk, never starts. An upload that
	# starts it has its lock open as 9.
	setsid sh -c 'echo $$ > "$3.new" && mv -f "$3.new" "$3" || exit 1
		exec 3<>"$1"; sh start.sh <&3 >>"$2" 2>&1' islet "$IN" "$LOG" "$PID" </dev/null >/dev/null 2>&1 9>&- &
	i=0
	while [ ! -f "$PID" ]; do
		if [ $i -ge 50 ]; then
			kill -s KILL -- "$!" "-$!" 2>/dev/null
			rm -f "$PID"
			echo "the server couldn't be started" >&2
			return 1
		fi
		sleep 0.1 2>/dev/null || sleep 1
		i=$((i + 1))
	done
	echo started
}

# Waits up to $1 seconds for the server to end.
gone() {
	i=0
	while alive "$pid"; do
		[ $i -lt "$1" ] || return 1
		sleep 1
		i=$((i + 1))
	done
}

stop() {
	if ! running; then rm -f "$PID"; echo stopped; return 0; fi
	pid=$(cat "$PID")
	send stop
	gone 90 || { kill -s TERM -- "-$pid" 2>/dev/null; gone 5; } || { kill -s KILL -- "-$pid" 2>/dev/null; gone 10; } ||
		{ echo "the server (process $pid) is still running" >&2; return 1; }
	rm -f "$PID" "$IN"
	echo stopped
}

saved() { n=$(grep -cE 'Saved the (game|world)' "$LOG" 2>/dev/null); echo "${n:-0}"; }

# Has the server save by itself again after a copy, however that ended.
resume() {
	# Nothing cuts this short; it takes a minute at most.
	trap '' HUP INT PIPE TERM
	trap - EXIT
	i=0
	while running && ! send save-on; do
		i=$((i + 1))
		if [ $i -ge 10 ]; then
			echo "the server doesn't answer, so it may not save by itself any more; send it the command save-on" >&2
			return 1
		fi
		sleep 1
	done
}

backup() {
	world=$(level)
	case "/$world/" in //*|/-*|*/./*|*/../*|*//*) echo "invalid level-name" >&2; return 1 ;; esac
	[ -d "$world" ] || { echo "no world yet" >&2; return 1; }
	# Those from before an update are counted apart: many updates in a day
	# must not push out the nightly ones.
	if [ "$1" = update ]; then kind=update-; keep=2; else kind=; keep=$KEEP; fi
	name="backups/world-$kind$(date +%Y%m%d-%H%M%S).tar.gz"
	# Paper keeps the Nether and the End in folders of their own.
	set -- "$world"
	for more in "${world}_nether" "${world}_the_end"; do [ -d "$more" ] && set -- "$@" "$more"; done
	if running; then
		before=$(saved)
		trap resume EXIT
		trap 'exit 1' HUP INT PIPE TERM
		send save-off
		send "save-all flush"
		i=0
		while [ $i -lt 120 ] && [ "$(saved)" -le "$before" ]; do sleep 1; i=$((i + 1)); done
	fi
	# Links, as to a disk of its own, are followed: the copy has to hold what
	# they lead to.
	links=$(find "$@" -type l -print 2>/dev/null | head -n 1)
	tar -czvf "$name.part" ${links:+-h} -- "$@" > "$name.part.list"
	ok=$?
	resume
	resumed=$?
	if [ $ok -eq 0 ] && [ -f "$world/level.dat" ] && ! grep -q '/level\.dat$' "$name.part.list"; then
		echo "the world isn't in the copy" >&2
		ok=1
	fi
	rm -f "$name.part.list"
	if [ $ok -ne 0 ]; then rm -f "$name.part"; return 1; fi
	if ! mv -f "$name.part" "$name" || [ ! -s "$name" ]; then
		rm -f "$name.part"
		echo "the copy couldn't be kept" >&2
		return 1
	fi
	ls -1t "backups/world-$kind"[0-9]*.tar.gz 2>/dev/null | tail -n +$((keep + 1)) | while read -r old; do rm -f "$old"; done
	[ $resumed = 0 ] || return 1
	echo "$name"
}

status() {
	if running; then echo state=running; else echo state=stopped; fi
	if running && grep -q 'Done (' "$LOG" 2>/dev/null; then echo ready=1; else echo ready=0; fi
	for f in $(ls -1t backups/world-*.tar.gz 2>/dev/null); do echo "backup=$(wc -c < "$f" | tr -d ' ') $f"; done
	echo "schedule=$(cat .islet/schedule 2>/dev/null)"
}

set_prop() {
	touch server.properties || return 1
	clean=$(printf '%s' "$2" | tr -d '\r\n')
	if grep -q "^$1=" server.properties; then
		# The value goes into sed's replacement: \ & and | are taken literally.
		v=$(printf '%s' "$clean" | sed 's/[\\&|]/\\&/g')
		sed -i "s|^$1=.*|$1=$v|" server.properties
	else
		printf '%s=%s\n' "$1" "$clean" >> server.properties
	fi
}

# MB, or 0 to fit the machine.
memory() {
	m=$1
	[ "$m" = 0 ] && m=auto
	if [ -f start.sh ]; then sed -i "s/^MC_MEMORY=.*/MC_MEMORY=\"\${MC_MEMORY:-$m}\"/" start.sh || return 1; fi
	[ "$m" = auto ] && return 0
	# Servers from before start.sh chose the memory.
	for f in start.sh user_jvm_args.txt; do
		if [ -f "$f" ]; then sed -i "s/-Xms[0-9]*[MmGg]/-Xms$1M/; s/-Xmx[0-9]*[MmGg]/-Xmx$1M/" "$f" || return 1; fi
	done
}

sha256() {
	if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1
}

# The Java listed in .islet/java-ARCH (its SHA-256, then where to get it)
# goes in java/, unless there is one already.
java_setup() {
	[ -x java/bin/java ] && return 0
	list=".islet/java-$(uname -m)"
	if [ ! -f "$list" ]; then
		command -v java >/dev/null 2>&1 && return 0
		echo "No Java for $(uname -m) is listed; install one." >&2
		return 1
	fi
	sum=$(head -n 1 "$list")
	for u in $(tail -n +2 "$list"); do
		rm -f .islet/jre.tar.gz
		if command -v curl >/dev/null 2>&1; then curl -fsSL --retry 2 --connect-timeout 15 -o .islet/jre.tar.gz "$u" || continue
		elif command -v wget >/dev/null 2>&1; then wget -q -T 15 -O .islet/jre.tar.gz "$u" || continue
		else echo "Neither curl nor wget is installed." >&2; return 1; fi
		[ "$(sha256 .islet/jre.tar.gz)" = "$sum" ] || continue
		rm -rf java.new && mkdir java.new && tar -xzf .islet/jre.tar.gz -C java.new --strip-components=1 && rm -rf java && mv java.new java
		rm -f .islet/jre.tar.gz
		[ -x java/bin/java ] && return 0
	done
	rm -f .islet/jre.tar.gz
	echo "Java couldn't be downloaded." >&2
	return 1
}

# Everything for a server folder copied here by hand.
setup() {
	echo "Installing Java..."
	java_setup || return 1
	chmod +x start.sh islet.sh 2>/dev/null
	echo "Starting at boot and backing up nightly: $(schedule 1 1)"
	start >/dev/null || return 1
	echo "Starting the server..."
	i=0
	while running && ! grep -q 'Done (' "$LOG" 2>/dev/null && [ $i -lt 600 ]; do sleep 2; i=$((i + 2)); done
	if ! running; then
		tail -n 30 "$LOG" >&2
		echo "The server stopped; see the log above." >&2
		return 1
	fi
	port=$(sed -n 's/^server-port=//p' server.properties | tail -n 1)
	echo "The server is running on port ${port:-25565}. Allow TCP ${port:-25565} in the firewall or security group so players can join."
}

# Starting at boot and a backup every night: cron when there is one, else
# systemd units when running as root. Prints which, or "none".
schedule() {
	how=$(set_schedule "$1" "$2")
	failed=$?
	[ $failed = 0 ] || how=none
	echo "$how" > .islet/schedule || return 1
	echo "$how"
	return $failed
}
set_schedule() {
	legacy="# islet:$HERE"
	tag="# islet:$HERE#"
	qhere=$(printf "'%s'" "$(printf '%s' "$HERE" | sed "s/'/'\\\\''/g")")
	unit="islet-$(printf %s "$HERE" | cksum | cut -d ' ' -f 1)"
	if command -v crontab >/dev/null 2>&1 && {
			# Exact tag match so /islet/survival never removes /islet/survival-2.
			crontab -l 2>/dev/null | awk -v t1="$legacy" -v t2="$tag" '
				{
					l = length($0)
					if (index($0, t2) > 0) next
					if (l >= length(t1) && substr($0, l - length(t1) + 1) == t1) next
					print
				}
			'
			[ "$1" = 1 ] && echo "@reboot sh $qhere/islet.sh start >/dev/null 2>&1 $tag"
			[ "$2" = 1 ] && echo "17 5 * * * sh $qhere/islet.sh backup >/dev/null 2>&1 $tag"
			true
		} | crontab - >&2; then
		echo cron
	elif [ "$(id -u)" = 0 ] && command -v systemctl >/dev/null 2>&1; then
		systemd=/etc/systemd/system
		sdhere=$(printf '%s' "$HERE" | sed 's/\\/\\\\/g; s/"/\\"/g; s/%/%%/g')
		rm -f "$systemd/$unit.service" "$systemd/$unit-backup.service" "$systemd/$unit-backup.timer"
		if [ "$1" = 1 ]; then
			printf '[Unit]\nDescription=Minecraft server in %s\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nType=oneshot\nRemainAfterExit=yes\nExecStart=/bin/sh "%s/islet.sh" start\nExecStop=/bin/sh "%s/islet.sh" stop\n\n[Install]\nWantedBy=multi-user.target\n' "$sdhere" "$sdhere" "$sdhere" > "$systemd/$unit.service" || return 1
		fi
		if [ "$2" = 1 ]; then
			printf '[Unit]\nDescription=Back up the Minecraft world in %s\n\n[Service]\nType=oneshot\nExecStart=/bin/sh "%s/islet.sh" backup\n' "$sdhere" "$sdhere" > "$systemd/$unit-backup.service" || return 1
			printf '[Unit]\nDescription=Nightly backup of the Minecraft world in %s\n\n[Timer]\nOnCalendar=*-*-* 05:17\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n' "$sdhere" > "$systemd/$unit-backup.timer" || return 1
		fi
		systemctl daemon-reload >&2 || return 1
		if [ "$1" = 1 ]; then systemctl enable "$unit.service" >&2 || return 1; fi
		if [ "$2" = 1 ]; then systemctl enable --now "$unit-backup.timer" >&2 || return 1; fi
		echo systemd
	else
		echo none
	fi
}

case "$1" in
	start) start ;;
	stop) stop ;;
	restart) stop >/dev/null && start ;;
	status) status ;;
	cmd) running || { echo "the server isn't running" >&2; exit 1; }; send "$2" ;;
	log) tail -n "${2:-200}" "$LOG" 2>/dev/null; true ;;
	backup) backup "$2" ;;
	set-prop) set_prop "$2" "$3" ;;
	memory) memory "$2" ;;
	schedule) schedule "$2" "$3" ;;
	setup) setup ;;
	*) sed -n '2,10p' "$0"; exit 2 ;;
esac

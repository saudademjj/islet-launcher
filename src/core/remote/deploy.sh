# Puts an uploaded server into its folder on the host, or puts back what was
# there. Runs in the server's folder with TASK (this upload's id), UPDATE (1
# when a server is there already), SEEN (what `seen` printed when this upload
# was prepared) and BACKUP (1 to copy the world first) set.
#
# Islet sends the first functions over SSH, one by one: what an upload brings
# waits in .islet/deploy-TASK/new and the server that runs is left alone. Then
# `begin` starts the switch, which the host makes by itself: a lost connection
# changes nothing about how it ends. That is with the new server started, or
# with everything back as it was. Cut off, as by a power cut, it is finished
# by `recover`: when the server is started again, or at the next upload.
W=.islet/deploy-$TASK
# The upload whose files may be half in place. `islet.sh start` heeds it.
SWITCHING=.islet/switching

# The new control script, for the server in this folder. It keeps the lock, so
# nobody takes over while it still stops a server; the server it starts doesn't.
control() { ISLET_HOME=$(pwd) ISLET_SWITCH=1 sh "$W/islet.sh" "$@"; }
# What was done is on the disk before what comes next, also after a power cut.
hard() { sync || true; }

there() { [ -e "$1" ] || [ -L "$1" ]; }
line() { printf '%s\n' "$1"; }
# The folder $1 goes in, made under $2.
parent() { case "$1" in */*) [ -d "$2/${1%/*}" ] || mkdir -p -- "$2/${1%/*}" ;; esac; }
# Puts the file $1 in the place of $2 in one step.
put() { cp -p -- "$1" "$2.part" && hard && mv -f -- "$2.part" "$2"; }
# Removes what is no longer needed, also folders that came read-only. Nothing
# depends on it.
drop() { rm -rf "$@" || { chmod -R u+rwX "$@"; rm -rf "$@"; } || true; } 2>/dev/null
mine() { [ "$(cat "$SWITCHING" 2>/dev/null)" = "$TASK" ]; }
# Which server is here: 1 or 0 for whether there is one, what tells it from
# others, and its game version. `probe_script` asks the same.
seen() {
	if [ -f islet.sh ]; then there=1; else there=0; fi
	line "$there $(cat .islet/last .islet/version islet.sh start.sh 2>/dev/null | cksum) $(head -n 1 .islet/version 2>/dev/null)"
}
# Held for as long as a switch or its recovery runs.
lock() {
	exec 9> .islet/lock
	# `look` takes it for a moment, too.
	for i in 1 2 3 4; do
		flock -n 9 && return 0
		sleep 1
	done
	echo "another upload is being put in place" >&2
	return 1
}

# --- Before the switch ------------------------------------------------------

work() { mkdir -p .islet && chmod 700 .islet && mkdir -p "$W/new"; }

# Receives an archive of $1 bytes.
receive() {
	work || return 1
	find .islet -maxdepth 1 -name 'deploy-*' -mtime +1 -exec rm -rf {} + 2>/dev/null
	cat > "$W/upload.tar.gz" && [ "$(wc -c < "$W/upload.tar.gz")" -eq "$1" ]
}

# A Java for the server: the archive with the SHA-256 $1 from the first of the
# other arguments that has it, or one received.
fetch_java() {
	work || return 1
	sum=$1
	shift
	for u in "$@"; do
		rm -f "$W/jre.tar.gz"
		if command -v curl >/dev/null 2>&1; then curl -fsSL --retry 2 --connect-timeout 15 -o "$W/jre.tar.gz" "$u" || continue
		else wget -q -T 15 -O "$W/jre.tar.gz" "$u" || continue; fi
		[ "$(sha256sum "$W/jre.tar.gz" | cut -d ' ' -f 1)" = "$sum" ] || continue
		unpack_java && return 0
	done
	return 1
}
receive_java() { work && cat > "$W/jre.tar.gz" && unpack_java; }
# Tried before the server's own Java makes way for it.
unpack_java() {
	rm -rf "$W/new/java"
	mkdir "$W/new/java" && tar -xzf "$W/jre.tar.gz" -C "$W/new/java" --strip-components=1 && rm -f "$W/jre.tar.gz" && "$W/new/java/bin/java" -version
}

# Unpacks the archive and lists what has to move: folders the server doesn't
# have yet, and single files that differ from the ones it has.
unpack() {
	work && tar -xzf "$W/upload.tar.gz" -C "$W/new" && rm -f "$W/upload.tar.gz" || return 1
	[ -f "$W/new/start.sh" ] && [ -f "$W/new/islet.sh" ] || { echo "the upload isn't a server" >&2; return 1; }
	chmod +x "$W/new/start.sh" "$W/new/islet.sh" && cp -- "$W/new/islet.sh" "$W/islet.sh" || return 1
	# The lists below have a name on each line.
	nl='
'
	broken=$(find "$W/new" -name "*$nl*" -print) || return 1
	for f in plugins/*.jar; do
		case "$f" in *"$nl"*) broken=$f ;; esac
	done
	[ -z "$broken" ] || { echo "a file name has a line break in it: $broken" >&2; return 1; }
	here=$(pwd)
	(
		cd "$W/new" || exit 1
		for e in * .[!.]*; do
			there "$e" || continue
			case "$UPDATE:$e" in *:java|*:start.sh|*:islet.sh|1:mods) continue ;; esac
			if [ -d "$e" ] && [ ! -L "$e" ] && there "$here/$e"; then
				find "$e" \( -type f -o -type l \) -print || exit 1
			else
				line "$e" || exit 1
			fi
		done
	) > "$W/all" || return 1
	while IFS= read -r f; do
		case "$UPDATE:$f" in
			1:plugins/*/*) ;;
			# Moved out before the new ones go in, see `plan`.
			1:plugins/*.jar) line "$f" || return 1; continue ;;
		esac
		if [ -f "$f" ] && cmp -s "$W/new/$f" "$f" 2>/dev/null; then continue; fi
		line "$f" || return 1
	done < "$W/all" > "$W/changed"
}

# --- The switch -------------------------------------------------------------

# Starts it. `worker` is this file with its settings, `configure` the commands
# that set the new server up.
begin() {
	rm -f "$W/stage" "$W/result" "$W/cancel" "$W"/ended.*
	setsid sh "$W/worker" switch_over </dev/null >/dev/null 2>"$W/worker.err" &
	i=0
	while [ ! -f "$W/stage" ] && [ ! -f "$W/result" ]; do
		# `look` tells what became of it.
		[ $i -lt 20 ] || { cancel; return 0; }
		sleep 1
		i=$((i + 1))
	done
}

# How far it is, and how it ended.
look() {
	over=0
	if flock -n .islet/lock true; then over=1; fi
	line "stage=$(cat "$W/stage" 2>/dev/null)"
	line "backup=$(tail -n 1 "$W/backup" 2>/dev/null)"
	line "copied=$(du -k backups/world-update-*.part 2>/dev/null | head -n 1 | cut -f 1)"
	if grep -q '^at=' "$W/result" 2>/dev/null; then
		cat "$W/result"
		return
	fi
	for how in ok failed cancelled stuck; do
		if [ -f "$W/ended.$how" ]; then over=0; line "ended=$how"; fi
	done
	[ $over = 0 ] || line "ended=gone"
	line "at=$(cat "$W/stage" 2>/dev/null)"
	tail -n 12 "$W/worker.err" 2>/dev/null
	return 0
}

# Heeded until the files change places.
cancel() { : > "$W/cancel"; }
asked() { [ -f "$W/cancel" ]; }

note() { line "$1" > "$W/stage.new" && mv -f "$W/stage.new" "$W/stage"; }
# Runs the rest as the stage $1, keeping what it says.
try() {
	stage=$1
	shift
	note "$stage" && "$@" > "$W/out" 2>&1
}

switch_over() {
	stage=lock
	if ! { lock && mark; } 2> "$W/out"; then
		settle failed
		return 1
	fi
	if steps; then
		settle ok
		return 0
	fi
	how=failed
	case "$stage" in lock|stop|backup) if asked; then how=cancelled; fi ;; esac
	failed=$stage
	tail -n 12 "$W/out" > "$W/why"
	restoring
	if undo 2>> "$W/why"; then settle "$how" "$failed" "$W/why"; else settle stuck "$failed" "$W/why"; fi
	return 1
}

steps() {
	if asked; then return 1; fi
	if [ "$UPDATE" = 1 ]; then try stop stop_server || return 1; fi
	if asked; then return 1; fi
	if [ "$BACKUP" = 1 ]; then try backup backup_world || return 1; fi
	if asked; then return 1; fi
	try replace replace && try configure sh "$W/configure" && try start start_new
}

# From here on a switch that is cut off gets recovered. What waits in new/ is
# on the disk by then, before anything makes way for it.
mark() {
	if there "$SWITCHING"; then echo "another upload was interrupted" >&2; return 1; fi
	# Made for a server that isn't there any more, this one could do without a
	# copy of the world, or even bring a world of its own.
	if [ "$(seen)" != "$SEEN" ]; then
		stage=changed
		echo "the server was changed while this upload was prepared" >&2
		return 1
	fi
	line "$TASK" > .islet/last.part && mv -f .islet/last.part .islet/last && line "$TASK" > "$W/marker" && hard && mv -f "$W/marker" "$SWITCHING" && hard
}

stop_server() {
	if control status | grep -q '^state=running'; then line 1 > "$W/ran" && hard || return 1; fi
	control stop
}
# From here on the new server may have converted the world. See `recover`.
start_new() { hard && control start; }

# A copy of the world, for a game version that would convert it for good. The
# server is stopped by then, so nothing is missing.
backup_world() {
	# Left by one that was cut off: `look` would take it for this one.
	rm -f backups/world-update-*.part*
	ISLET_HOME=$(pwd) setsid sh "$W/islet.sh" backup update > "$W/backup" 2> "$W/backup.err" </dev/null &
	copy=$!
	(while kill -s 0 "$copy"; do
		if asked; then kill -s KILL -- "-$copy"; fi
		sleep 1
	done) >/dev/null 2>&1 9>&- &
	watch=$!
	wait "$copy"
	code=$?
	kill "$watch" 2>/dev/null
	[ $code = 0 ] && return 0
	rm -f backups/world-update-*.part*
	cat "$W/backup.err" >&2
	# Only a server that never ran has nothing to copy.
	grep -q 'no world yet' "$W/backup.err" || return 1
	worlds=$(find -L . \( -path ./.islet -o -path ./backups -o -path ./java -o -path ./libraries \) -prune -o -name level.dat -print) || return 1
	[ -z "$worlds" ] || { echo "server.properties names another world than $worlds" >&2; return 1; }
}

# The moves to make, all known before the first one: "T path" takes a file or
# folder out of the way, into old/, and "P path" puts the new one there.
swap() {
	if there "$1"; then line "T $1" || return 1; fi
	line "P $1"
}
# "E path" is a file that stays, see below.
plan() {
	for f in $EDITED; do
		if [ -f "$f" ]; then line "E $f" || return 1; fi
	done
	swap start.sh || return 1
	# An update replaces the mods and plugins outright, so removed ones go.
	if [ "$UPDATE" = 1 ]; then
		if there mods; then line "T mods" || return 1; fi
		if there "$W/new/mods"; then line "P mods" || return 1; fi
		for jar in plugins/*.jar; do
			if [ -f "$jar" ]; then line "T $jar" || return 1; fi
		done
	fi
	if [ -d "$W/new/java" ]; then swap java || return 1; fi
	while IFS= read -r f; do
		case "$UPDATE:$f" in
			1:plugins/*/*) swap "$f" ;;
			1:plugins/*.jar) line "P $f" ;;
			*) swap "$f" ;;
		esac || return 1
	done < "$W/changed"
}

# These stay where they are and get edited or, as the control script, replaced
# in one step. That one goes last when they are put back.
EDITED="server.properties user_jvm_args.txt .islet/keep islet.sh"

replace() {
	mkdir -p "$W/old" "$W/kept" && plan > "$W/plan.new" || return 1
	for f in $EDITED; do
		if [ -f "$f" ]; then parent "$f" "$W/kept" && cp -p -- "$f" "$W/kept/$f" || return 1; fi
	done
	hard
	mv -f "$W/plan.new" "$W/plan" && hard || return 1
	# First: from now on the script that runs at boot heeds the marker.
	put "$W/islet.sh" islet.sh && hard || return 1
	while IFS= read -r move; do
		f=${move#? }
		case "$move" in
			T*) parent "$f" "$W/old" && mv -- "$f" "$W/old/$f" ;;
			P*) parent "$f" . && mv -- "$W/new/$f" "$f" ;;
		esac || return 1
	done < "$W/plan"
}

# Undoes `replace`, however far it came. Where a file is says what is left to
# do for it, so this can be cut off or fail and run again.
restore() {
	[ -f "$W/plan" ] || return 0
	left=0
	while IFS= read -r move; do
		f=${move#? }
		case "$move" in P*) ;; *) continue ;; esac
		# In new/ it was never put in place, or is out of there again.
		if there "$W/new/$f" || ! there "$f"; then continue; fi
		parent "$f" "$W/new" && mv -- "$f" "$W/new/$f" || left=1
	done < "$W/plan"
	while IFS= read -r move; do
		f=${move#? }
		case "$move" in T*) ;; *) continue ;; esac
		if there "$W/old/$f"; then
			if there "$f"; then
				# Still the new one: aside, it would be missing the next time.
				if ! there "$W/new/$f" && grep -qxF -e "P $f" "$W/plan"; then left=1; continue; fi
				aside "$f" || { left=1; continue; }
			fi
			parent "$f" . && mv -- "$W/old/$f" "$f" || left=1
		elif ! there "$f"; then
			echo "$f is missing" >&2
			left=1
		fi
	done < "$W/plan"
	for f in $EDITED; do
		# An older one may not heed the marker, so only when all is back.
		if [ "$f" = islet.sh ] && [ $left = 1 ]; then continue; fi
		if [ -f "$W/kept/$f" ]; then
			# Moved: a copy would need room on a disk that may be full.
			mv -f -- "$W/kept/$f" "$f" || left=1
		elif ! grep -qxF -e "E $f" "$W/plan"; then
			rm -f -- "$f" || left=1
		fi
	done
	[ $left = 0 ] || { echo "some files couldn't be put back; they are in $W" >&2; return 1; }
}
# Something new in the place of an old file, as a folder the new server made.
aside() { spare=$(mktemp -d "$W/aside.XXXXXX") && mv -- "$1" "$spare/"; }

# Noted, or a server started while undoing would look like the new one.
restoring() { note restore || rm -f "$W/stage"; hard; }
# Everything as before the switch, and running if it ran.
undo() {
	# One that has been told to stop still looks as if it ran.
	if [ -f "$W/plan" ] || [ -f "$W/ran" ]; then control stop >/dev/null || return 1; fi
	restore || return 1
	# What the upload brought makes room for the server that starts. Without it
	# `restore` would take the old files for new ones, so the plan goes first.
	hard
	rm -f "$W/plan" && hard || return 1
	drop "$W/new"
	if [ -f "$W/ran" ]; then control start >/dev/null || return 1; fi
}

# Notes the end $1 ("ok", "failed", "cancelled" or "stuck"), the stage $2 that
# led to it and the messages in the file $3. A stuck one keeps its marker and
# files for `recover`.
settle() {
	at=${2:-$stage}
	{ line "ended=$1" && line "at=$at" && cat "${3:-$W/out}"; } > "$W/result.new" 2>/dev/null
	told=$?
	# Told before the marker goes: without both nobody could say how it ended.
	if [ $told = 0 ]; then
		mv -f "$W/result.new" "$W/result" || return 1
	else
		# The disk is full, but an empty file needs no room.
		rm -f "$W/result.new" "$W/result" "$W"/ended.*
		: > "$W/ended.$1"
	fi
	if [ "$1" != stuck ]; then
		hard
		if mine; then rm -f "$SWITCHING" && hard || return 1; fi
		drop "$W/new" "$W/old" "$W/kept"
	fi
	if [ $told != 0 ] && { line "ended=$1" && line "at=$at"; } > "$W/result.new" 2>/dev/null; then mv -f "$W/result.new" "$W/result"; fi
	return 0
}

# Finishes a switch that was cut off.
recover() {
	trap '' HUP PIPE
	lock || return 1
	mine || return 0
	stage=$(cat "$W/stage" 2>/dev/null)
	how=failed
	line "the update was interrupted" > "$W/why"
	if [ "$stage" = start ]; then
		# The new server may have run and converted the world, so it stays.
		if control start >/dev/null 2>> "$W/why"; then settle ok; return; fi
		how=stuck
	else
		restoring
		undo 2>> "$W/why" || how=stuck
	fi
	settle "$how" "$stage" "$W/why"
	[ "$how" = failed ] || { cat "$W/why" >&2; return 1; }
}

# Clears away what this upload left, unless it is still being put in place.
discard() {
	# An end is told a little before all is cleared away.
	if [ -f "$W/result" ]; then
		for i in 1 2 3 4 5 6 7 8 9 10; do
			if flock -n .islet/lock true; then break; fi
			sleep 1
		done
	fi
	if mine; then return 0; fi
	if [ -f "$W/stage" ] && [ ! -f "$W/result" ] && ! flock -n .islet/lock true; then return 0; fi
	rm -rf "$W"
}

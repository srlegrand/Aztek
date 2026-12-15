#!/bin/sh
# A Slurm cluster of one machine, this one, for trying the Compute context's `slurm` mode for real.
#
#   sudo tools/slurm/local-cluster.sh start    # installs what is missing, writes the settings, starts the daemons
#   sudo tools/slurm/local-cluster.sh stop     # stops them
#   tools/slurm/local-cluster.sh status        # sinfo and squeue
#
# Debian and Ubuntu (apt). The settings go to /etc/slurm and are written only when absent, so a cluster already set up
# on the machine is never changed. Slurm 23.11 as Ubuntu 24.04 ships it holds every job back as InvalidAccount
# unless accounting is on, so this also starts MariaDB and slurmdbd, and adds an account `mantis` holding the user who
# started it (or SUDO_USER) and root.
set -eu

conf=/etc/slurm
host=$(hostname -s)
user=${SUDO_USER:-$(id -un)}

need_root() {
    [ "$(id -u)" = 0 ] || { echo "$0 $1: run as root (sudo)" >&2; exit 1; }
}

install_missing() {
    missing=""
    for pair in sbatch:slurm-client slurmctld:slurmctld slurmd:slurmd slurmdbd:slurmdbd munged:munge mariadbd:mariadb-server; do
        command -v "${pair%%:*}" >/dev/null 2>&1 || [ -x "/usr/sbin/${pair%%:*}" ] || missing="$missing ${pair#*:}"
    done
    if [ -n "$missing" ]; then
        echo "installing:$missing"
        DEBIAN_FRONTEND=noninteractive apt-get install -y -q $missing >/dev/null
    fi
}

write_settings() {
    mkdir -p "$conf" /var/spool/slurmctld /var/spool/slurmd /var/log/slurm
    if [ ! -f "$conf/slurm.conf" ]; then
        # The node as slurmd sees it: CPUs and memory of this machine.
        node=$(slurmd -C | head -n 1 | sed "s/^NodeName=[^ ]*/NodeName=$host/")
        cat >"$conf/slurm.conf" <<EOF
ClusterName=local
SlurmctldHost=$host
AuthType=auth/munge
SlurmUser=root
ProctrackType=proctrack/linuxproc
TaskPlugin=task/none
MpiDefault=none
MailProg=/bin/true
SelectType=select/cons_tres
SelectTypeParameters=CR_Core
ReturnToService=2
SlurmctldPidFile=/run/slurmctld.pid
SlurmdPidFile=/run/slurmd.pid
SlurmdSpoolDir=/var/spool/slurmd
StateSaveLocation=/var/spool/slurmctld
SlurmctldLogFile=/var/log/slurm/slurmctld.log
SlurmdLogFile=/var/log/slurm/slurmd.log
AccountingStorageType=accounting_storage/slurmdbd
JobCompType=jobcomp/none
$node State=UNKNOWN
PartitionName=debug Nodes=$host Default=YES MaxTime=INFINITE State=UP
EOF
    fi
    if [ ! -f "$conf/slurmdbd.conf" ]; then
        cat >"$conf/slurmdbd.conf" <<EOF
AuthType=auth/munge
DbdHost=localhost
SlurmUser=root
StorageType=accounting_storage/mysql
StorageHost=localhost
StorageUser=slurm
StoragePass=slurm-local
StorageLoc=slurm_acct_db
LogFile=/var/log/slurm/slurmdbd.log
PidFile=/run/slurmdbd.pid
EOF
        chmod 600 "$conf/slurmdbd.conf"
    fi
}

wait_for() {
    # wait_for <seconds> <command...>: true once the command succeeds.
    n=$1
    shift
    while [ "$n" -gt 0 ]; do
        "$@" >/dev/null 2>&1 && return 0
        sleep 1
        n=$((n - 1))
    done
    return 1
}

start() {
    need_root start
    install_missing
    write_settings
    if ! pgrep -x munged >/dev/null; then
        mkdir -p /run/munge && chown munge:munge /run/munge
        [ -f /etc/munge/munge.key ] || /usr/sbin/mungekey -c
        chown munge:munge /etc/munge/munge.key
        su -s /bin/sh munge -c /usr/sbin/munged
    fi
    if ! pgrep -x mariadbd >/dev/null; then
        mkdir -p /run/mysqld && chown mysql:mysql /run/mysqld
        (mysqld_safe >/dev/null 2>&1 &)
        wait_for 30 mysql -e "select 1" || { echo "MariaDB did not start" >&2; exit 1; }
    fi
    mysql -e "create database if not exists slurm_acct_db; create user if not exists 'slurm'@'localhost' identified by 'slurm-local'; grant all on slurm_acct_db.* to 'slurm'@'localhost';"
    pgrep -x slurmdbd >/dev/null || slurmdbd
    wait_for 30 sacctmgr -n list cluster || { echo "slurmdbd did not answer" >&2; exit 1; }
    sacctmgr -n list cluster format=cluster | grep -qw local || sacctmgr -i add cluster local >/dev/null
    sacctmgr -n list account format=account | grep -qw mantis || sacctmgr -i add account mantis >/dev/null
    for u in root "$user"; do
        sacctmgr -n list user format=user | grep -qw "$u" || sacctmgr -i add user "$u" account=mantis defaultaccount=mantis >/dev/null
    done
    pgrep -x slurmctld >/dev/null || slurmctld
    pgrep -x slurmd >/dev/null || slurmd
    wait_for 30 sh -c "sinfo -h -o %T | grep -q idle" || { echo "the node did not come up idle: sinfo says $(sinfo -h -o %T)" >&2; exit 1; }
    sinfo
}

stop() {
    need_root stop
    # Only the daemons this script starts; MariaDB and munge may serve other things and are left.
    for d in slurmd slurmctld slurmdbd; do
        pkill -x "$d" 2>/dev/null || true
    done
}

case "${1:-}" in
    start) start ;;
    stop) stop ;;
    status) sinfo && squeue ;;
    *) echo "usage: $0 start|stop|status" >&2; exit 2 ;;
esac

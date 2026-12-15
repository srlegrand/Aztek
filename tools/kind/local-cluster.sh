#!/bin/sh
# A Kubernetes cluster of one node in Docker (kind), for trying the Compute context's `kubernetes` mode for real.
#
#   sudo tools/kind/local-cluster.sh start [folder ...]   # starts Docker if needed, makes the cluster `aztek`
#   sudo tools/kind/local-cluster.sh image                # builds the task image `aztek-task:local` and loads it
#   sudo tools/kind/local-cluster.sh stop                 # deletes the cluster
#   tools/kind/local-cluster.sh status                    # nodes and Aztek's Jobs
#
# The folders given (by default this repository and /var/tmp/aztek-k8s) are mounted into the node at the same paths,
# so a task's container can mount them as hostPath and finds the program and the run's copy of the scene where this
# machine has them: set the dispatcher's `mounts` to the same folders. kind and kubectl are fetched into
# ~/.local/bin when they are not on the PATH.
#
# Where the kernel will not let even root lower a process's oom_score_adj (some containers and sandboxes drop
# CAP_SYS_RESOURCE), the node's runc is wrapped by runc-clamp, which raises a negative oomScoreAdj to 0: without it no
# pod starts there, the control plane's own included.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
name=aztek
kind_version=v0.27.0
image=aztek-task:local
base=${AZTEK_K8S_BASE:-mirror.gcr.io/library/ubuntu:24.04}

need_root() {
    [ "$(id -u)" = 0 ] || { echo "$0 $1: run as root (sudo)" >&2; exit 1; }
}

tools() {
    mkdir -p "$HOME/.local/bin"
    PATH="$HOME/.local/bin:$PATH"
    if ! command -v kind >/dev/null 2>&1; then
        echo "fetching kind $kind_version"
        curl -fsSL -o "$HOME/.local/bin/kind" "https://kind.sigs.k8s.io/dl/$kind_version/kind-linux-amd64"
        chmod +x "$HOME/.local/bin/kind"
    fi
    if ! command -v kubectl >/dev/null 2>&1; then
        version=$(curl -fsSL https://dl.k8s.io/release/stable.txt)
        echo "fetching kubectl $version"
        curl -fsSL -o "$HOME/.local/bin/kubectl" "https://dl.k8s.io/release/$version/bin/linux/amd64/kubectl"
        chmod +x "$HOME/.local/bin/kubectl"
    fi
}

docker_up() {
    docker info >/dev/null 2>&1 && return 0
    command -v dockerd >/dev/null 2>&1 || { echo "$0: Docker is not installed" >&2; exit 1; }
    echo "starting dockerd"
    nohup dockerd >/var/log/aztek-dockerd.log 2>&1 &
    for _ in $(seq 30); do
        docker info >/dev/null 2>&1 && return 0
        sleep 1
    done
    echo "$0: dockerd did not start; see /var/log/aztek-dockerd.log" >&2
    exit 1
}

# 0 when this kernel refuses a negative oom_score_adj to root.
oom_refused() {
    ! sh -c 'echo -1 > /proc/self/oom_score_adj' 2>/dev/null
}

start() {
    need_root start
    tools
    docker_up
    if kind get clusters 2>/dev/null | grep -qx "$name"; then
        echo "the cluster $name is already there"
        return 0
    fi
    [ $# -gt 0 ] || set -- "$repo" /var/tmp/aztek-k8s
    config=$(mktemp)
    {
        echo "kind: Cluster"
        echo "apiVersion: kind.x-k8s.io/v1alpha4"
        echo "nodes:"
        echo "- role: control-plane"
        echo "  extraMounts:"
        for folder in "$@"; do
            mkdir -p "$folder"
            folder=$(cd "$folder" && pwd)
            echo "  - hostPath: $folder"
            echo "    containerPath: $folder"
        done
        if oom_refused; then
            echo "  - hostPath: $here/runc-clamp"
            echo "    containerPath: /usr/local/bin/runc-clamp"
            echo "containerdConfigPatches:"
            echo "- |-"
            echo "  [plugins.\"io.containerd.grpc.v1.cri\".containerd.runtimes.runc.options]"
            echo "    BinaryName = \"/usr/local/bin/runc-clamp\""
        fi
    } >"$config"
    oom_refused && echo "this kernel refuses a negative oom_score_adj: the node's runc is wrapped by runc-clamp"
    kind create cluster --name "$name" --config "$config" --wait 120s
    rm -f "$config"
    kubectl --context "kind-$name" get nodes
}

# The image a task runs in: Ubuntu 24.04 with what the program's bundle does not carry. The program itself is not in
# it: it comes from the folder mounted.
image() {
    need_root image
    tools
    docker_up
    dir=$(mktemp -d)
    cat >"$dir/Dockerfile" <<EOF
FROM $base
RUN apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends \\
    libgl1 libegl1 libopengl0 libglx0 libfontconfig1 libfreetype6 libxkbcommon0 libxkbcommon-x11-0 libdbus-1-3 \\
    libx11-6 libx11-xcb1 libxcb1 libxcb-cursor0 libxcb-icccm4 libxcb-image0 libxcb-keysyms1 libxcb-randr0 \\
    libxcb-render-util0 libxcb-shape0 libxcb-xinerama0 libxcb-xkb1 libxcb-xfixes0 libxcb-sync1 libxcb-glx0 \\
    libxrender1 libxext6 libxi6 libsm6 libice6 libglib2.0-0t64 libvulkan1 ca-certificates \\
    && rm -rf /var/lib/apt/lists/*
ENV QT_QPA_PLATFORM=offscreen
EOF
    docker build --network host ${http_proxy:+--build-arg http_proxy=$http_proxy} ${https_proxy:+--build-arg https_proxy=$https_proxy} \
        ${HTTP_PROXY:+--build-arg HTTP_PROXY=$HTTP_PROXY} ${HTTPS_PROXY:+--build-arg HTTPS_PROXY=$HTTPS_PROXY} -t "$image" "$dir"
    rm -rf "$dir"
    kind load docker-image "$image" --name "$name"
    echo "loaded $image into $name: set the dispatcher's image to $image"
}

stop() {
    need_root stop
    tools
    kind delete cluster --name "$name"
}

status() {
    tools
    kubectl --context "kind-$name" get nodes
    kubectl --context "kind-$name" get jobs -A -l aztek-job
}

cmd=${1:-}
[ $# -gt 0 ] && shift
case "$cmd" in
    start) start "$@" ;;
    image) image ;;
    stop) stop ;;
    status) status ;;
    *) echo "usage: $0 start [folder ...] | image | stop | status" >&2; exit 2 ;;
esac

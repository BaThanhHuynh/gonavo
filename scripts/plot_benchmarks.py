from pathlib import Path
import sys
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
PREVIEW_DIR = Path(sys.argv[1]) if len(sys.argv) > 1 else None

BLUE = "#0072B2"
GRAY = "#94A3B8"
SLATE = "#475569"
VERMILION = "#D55E00"
TEAL = "#009E73"
TEXT = "#111827"
MUTED = "#4B5563"
GRID = "#E5E7EB"
SPINE = "#9CA3AF"


def configure_style():
    plt.rcParams.update(
        {
            "figure.facecolor": "#FFFFFF",
            "axes.facecolor": "#FFFFFF",
            "axes.edgecolor": SPINE,
            "axes.linewidth": 0.8,
            "axes.labelcolor": TEXT,
            "axes.titlecolor": TEXT,
            "xtick.color": MUTED,
            "ytick.color": MUTED,
            "text.color": TEXT,
            "font.family": "sans-serif",
            "font.sans-serif": ["DejaVu Sans", "Segoe UI", "Arial"],
            "font.size": 9.5,
            "axes.titlesize": 10.5,
            "axes.titleweight": "bold",
            "axes.labelsize": 9.5,
            "xtick.labelsize": 9.0,
            "ytick.labelsize": 9.0,
            "legend.fontsize": 8.8,
            "svg.fonttype": "none",
        }
    )


def style_axes(ax, grid_axis="y"):
    ax.spines["top"].set_visible(False)
    ax.spines["right"].set_visible(False)
    ax.spines["left"].set_color(SPINE)
    ax.spines["bottom"].set_color(SPINE)
    ax.tick_params(axis="both", length=3.5, width=0.8, color=SPINE)
    ax.set_axisbelow(True)
    ax.grid(axis=grid_axis, color=GRID, linestyle="--", linewidth=0.75)


def save_figure(fig, stem):
    svg_path = ASSETS / f"{stem}.svg"
    fig.savefig(svg_path, format="svg", bbox_inches="tight", pad_inches=0.18)
    if PREVIEW_DIR is not None:
        PREVIEW_DIR.mkdir(parents=True, exist_ok=True)
        fig.savefig(
            PREVIEW_DIR / f"{stem}.png",
            format="png",
            dpi=200,
            bbox_inches="tight",
            pad_inches=0.18,
        )
    plt.close(fig)


def plot_everything_comparison():
    fig, axes = plt.subplots(
        1, 3, figsize=(10.4, 3.85), gridspec_kw={"width_ratios": [1.55, 1.0, 1.0]}
    )
    fig.subplots_adjust(wspace=0.38, top=0.73, bottom=0.22, left=0.07, right=0.98)

    ax = axes[0]
    style_axes(ax, "y")
    labels = ["Median (p50)", "Tail (p95)"]
    gonavo_ms = [2.90, 4.85]
    ev_ms = [11.82, 15.89]
    x = np.arange(len(labels))
    w = 0.34
    b1 = ax.bar(x - w / 2, gonavo_ms, w, label="Gonavo", color=BLUE, edgecolor="none")
    b2 = ax.bar(
        x + w / 2, ev_ms, w, label="Everything 1.4.1.1032", color=GRAY, edgecolor="none"
    )
    ax.set_xticks(x)
    ax.set_xticklabels(labels)
    ax.set_ylabel("Latency (ms)")
    ax.set_ylim(0, 19.5)
    ax.set_title("(a) Paired Query Latency (n = 900)", loc="left", pad=8)
    for bar, val in zip(b1, gonavo_ms):
        ax.text(
            bar.get_x() + bar.get_width() / 2,
            val + 0.45,
            f"{val:.2f}",
            ha="center",
            va="bottom",
            fontsize=8.5,
            fontweight="bold",
            color=BLUE,
        )
    for bar, val in zip(b2, ev_ms):
        ax.text(
            bar.get_x() + bar.get_width() / 2,
            val + 0.45,
            f"{val:.2f}",
            ha="center",
            va="bottom",
            fontsize=8.5,
            color=SLATE,
        )

    ax = axes[1]
    style_axes(ax, "y")
    tools = ["Gonavo", "Everything 1.4"]
    ready_s = [1.99, 7.47]
    bars = ax.bar(tools, ready_s, width=0.52, color=[BLUE, GRAY])
    ax.set_ylabel("Seconds (s)")
    ax.set_ylim(0, 9.2)
    ax.set_title("(b) Cold Index Ready (n = 1)", loc="left", pad=8)
    for bar, val, col in zip(bars, ready_s, [BLUE, SLATE]):
        ax.text(
            bar.get_x() + bar.get_width() / 2,
            val + 0.22,
            f"{val:.2f} s",
            ha="center",
            va="bottom",
            fontsize=8.5,
            fontweight="bold" if col == BLUE else "normal",
            color=col,
        )

    ax = axes[2]
    style_axes(ax, "y")
    ram_mib = [94.7, 61.9]
    bars = ax.bar(tools, ram_mib, width=0.52, color=[BLUE, GRAY])
    ax.set_ylabel("Working Set (MiB)")
    ax.set_ylim(0, 118)
    ax.set_title("(c) Process RAM (10 samples)", loc="left", pad=8)
    for bar, val, col, suffix in zip(bars, ram_mib, [BLUE, SLATE], ["", "*"]):
        ax.text(
            bar.get_x() + bar.get_width() / 2,
            val + 2.8,
            f"{val:.1f}{suffix}",
            ha="center",
            va="bottom",
            fontsize=8.5,
            fontweight="bold" if col == BLUE else "normal",
            color=col,
        )

    handles, legend_labels = axes[0].get_legend_handles_labels()
    fig.legend(
        handles,
        legend_labels,
        loc="upper left",
        bbox_to_anchor=(0.062, 0.90),
        ncol=2,
        frameon=False,
    )
    fig.suptitle(
        "Gonavo vs Everything 1.4.1.1032 on the Same 1.04M-Item NTFS Volume (Lower Is Better)",
        x=0.07,
        y=0.96,
        ha="left",
        fontsize=11.5,
        fontweight="bold",
    )
    fig.text(
        0.07,
        0.03,
        "Scope: Windows 11 x64 NVMe SSD (D:), 15 queries x 3 runs x 20 rounds (900 interleaved pairs; 899/900 Gonavo faster; 100% result parity).\n"
        "*Everything Working Set counts client process only and excludes its shared Windows service process.",
        fontsize=7.8,
        color=MUTED,
        linespacing=1.35,
    )
    save_figure(fig, "bench-everything")


def plot_scaling_and_1m_latency():
    fig, axes = plt.subplots(1, 2, figsize=(10.4, 3.85))
    fig.subplots_adjust(wspace=0.28, top=0.79, bottom=0.23, left=0.07, right=0.98)

    ax = axes[0]
    style_axes(ax, "both")
    counts_k = np.array([100, 300, 600, 1000], dtype=float)
    priv_mb = np.array([5.4, 16.6, 34.6, 56.9], dtype=float)
    build_ms = [217, 688, 1575, 2557]

    slope, intercept = np.polyfit(counts_k, priv_mb, 1)
    pred = slope * counts_k + intercept
    ss_res = np.sum((priv_mb - pred) ** 2)
    ss_tot = np.sum((priv_mb - np.mean(priv_mb)) ** 2)
    r2 = 1.0 - ss_res / ss_tot
    bytes_per_item = slope * 1024.0 * 1024.0 / 1000.0

    xs = np.linspace(0, 1050, 100)
    ax.plot(
        xs,
        slope * xs + intercept,
        linestyle="--",
        linewidth=1.2,
        color=GRAY,
        label=f"OLS linear fit ({bytes_per_item:.1f} B/item, R^2 = {r2:.4f})",
    )
    ax.scatter(counts_k, priv_mb, s=48, color=BLUE, zorder=4, label="Measured Private Commit")
    offsets = [(10, -5, "left"), (10, -11, "left"), (-8, 9, "right"), (6, 9, "right")]
    for cx, cy, bms, (ox, oy, ha) in zip(counts_k, priv_mb, build_ms, offsets):
        ax.annotate(
            f"{cy:.1f} MiB ({bms} ms)",
            (cx, cy),
            xytext=(ox, oy),
            textcoords="offset points",
            fontsize=8.0,
            color=TEXT,
            ha=ha,
        )
    ax.set_xlim(0, 1100)
    ax.set_ylim(0, 76)
    ax.set_xticks([0, 200, 400, 600, 800, 1000])
    ax.set_xticklabels(["0", "200k", "400k", "600k", "800k", "1.0M"])
    ax.set_xlabel("Indexed items (synthetic corpus)")
    ax.set_ylabel("Delta Private Commit (MiB)")
    ax.set_title("(a) Memory Scaling and Index Build Time", loc="left", pad=8)
    ax.legend(loc="upper left", frameon=False, fontsize=8.2)

    ax = axes[1]
    style_axes(ax, "y")
    pcts = ["p50\n(Median)", "p95", "p99", "Max"]
    vals = [0.11, 3.06, 3.49, 4.01]
    bars = ax.bar(pcts, vals, width=0.62, color=BLUE)
    ax.axhline(
        6.94,
        color=TEAL,
        linestyle="--",
        linewidth=1.4,
        label="144 Hz frame budget (6.94 ms)",
    )
    ax.set_ylim(0, 9.0)
    ax.set_ylabel("Query Latency (ms)")
    ax.set_title("(b) 1,000,016-Item Query Latency (n = 300)", loc="left", pad=8)
    for bar, val in zip(bars, vals):
        if val > 14.5:
            ax.text(
                bar.get_x() + bar.get_width() / 2,
                val - 1.4,
                f"{val:.2f} ms",
                ha="center",
                va="top",
                fontsize=7.8,
                fontweight="bold",
                color="#FFFFFF",
            )
        else:
            ax.text(
                bar.get_x() + bar.get_width() / 2,
                val + 0.22,
                f"{val:.2f} ms",
                ha="center",
                va="bottom",
                fontsize=8.5,
                fontweight="bold",
                color=BLUE,
            )
    ax.legend(loc="upper left", frameon=False, fontsize=8.2)

    fig.suptitle(
        "Core Engine Scaling and 1M-Item Query Distribution (v0.2.50, Release)",
        x=0.07,
        y=0.95,
        ha="left",
        fontsize=11.5,
        fontweight="bold",
    )
    fig.text(
        0.07,
        0.03,
        "Scope: In-process Catalog + SearchIndex including size and modified metadata (no IPC/ACL). 1M benchmark: 20 rounds x 15 queries.\n"
        "Additional checks: 20k USN storm 30 ms; 16-thread parallel 9,756 QPS (250k items); 100k-dir folder sizes 22.3 ms; 10k fuzz 0 panics.",
        fontsize=7.8,
        color=MUTED,
        linespacing=1.35,
    )
    save_figure(fig, "bench-scale")


def plot_live_stress_and_usn():
    fig, axes = plt.subplots(
        1, 2, figsize=(10.4, 3.85), gridspec_kw={"width_ratios": [1.35, 1.0]}
    )
    fig.subplots_adjust(wspace=0.45, top=0.79, bottom=0.23, left=0.07, right=0.98)

    ax = axes[0]
    style_axes(ax, "y")
    metrics = ["p50 (Median)", "p95", "Max"]
    normal = [39, 87, 88]
    burst = [41, 86, 218]
    pressure = [75, 134, 155]
    x = np.arange(len(metrics))
    w = 0.25
    b1 = ax.bar(x - w, normal, w, label="Normal ~86% RAM (n = 30)", color=BLUE)
    b2 = ax.bar(x, burst, w, label="Sustained burst (n = 300)", color=GRAY)
    b3 = ax.bar(
        x + w, pressure, w, label="97% RAM + 4-thread CPU (n = 50)", color=VERMILION
    )
    ax.set_xticks(x)
    ax.set_xticklabels(metrics)
    ax.set_ylabel("End-to-End CLI Latency (ms)")
    ax.set_ylim(0, 265)
    ax.set_title("(a) Live Service Query Latency Under Load", loc="left", pad=8)
    for group, col in [(b1, BLUE), (b2, SLATE), (b3, VERMILION)]:
        for bar in group:
            val = bar.get_height()
            ax.text(
                bar.get_x() + bar.get_width() / 2,
                val + 5.0,
                f"{int(val)}",
                ha="center",
                va="bottom",
                fontsize=8.2,
                fontweight="bold" if col != SLATE else "normal",
                color=col,
            )
    ax.legend(loc="upper left", frameon=False, fontsize=8.0)

    ax = axes[1]
    style_axes(ax, "x")
    events = ["Rename\n(updated)", "Create\n(visible)", "Delete\n(removed)"]
    usn_ms = [71, 54, 48]
    y = np.arange(len(events))
    bars = ax.barh(y, usn_ms, height=0.48, color=BLUE)
    ax.set_yticks(y)
    ax.set_yticklabels(events)
    ax.set_xlabel("Detection Latency incl. CLI Spawn (ms)")
    ax.set_xlim(0, 92)
    ax.set_title("(b) Live NTFS USN Propagation (D:)", loc="left", pad=8)
    for bar, val in zip(bars, usn_ms):
        ax.text(
            val + 2.2,
            bar.get_y() + bar.get_height() / 2,
            f"{val} ms",
            ha="left",
            va="center",
            fontsize=8.5,
            fontweight="bold",
            color=BLUE,
        )

    fig.suptitle(
        "Live Windows Service Resilience Under 97% RAM Pressure and Real-Time USN Events",
        x=0.07,
        y=0.95,
        ha="left",
        fontsize=11.5,
        fontweight="bold",
    )
    fig.text(
        0.07,
        0.03,
        "Scope: Live Gonavo v0.2.9 service across C: + D: (includes cold CLI process spawn + Named Pipe IPC + per-user NTFS ACL).\n"
        "Reliability: 0 errors across 300-query burst, 200-query 20-worker storm, and 50 queries at 97% RAM (+0.0 MB RAM / +0 handles on repeat burst).",
        fontsize=7.8,
        color=MUTED,
        linespacing=1.35,
    )
    save_figure(fig, "bench-stress")


def main():
    configure_style()
    plot_everything_comparison()
    plot_scaling_and_1m_latency()
    plot_live_stress_and_usn()


if __name__ == "__main__":
    main()

from glob import glob
from os import environ
from os.path import abspath, basename, dirname, join

import pandas as pd
import plotly.express as px


def is_on_github_actions():
    return ("CI" in environ and environ["CI"] and "GITHUB_RUN_ID" in environ)


def summarize_abs_diff(series):
    return {
        "count": int(series.count()),
        "min": series.min(),
        "q25": series.quantile(0.25, interpolation="higher"),
        "mean": series.mean(),
        "median": series.median(),
        "q75": series.quantile(0.75, interpolation="higher"),
        "q99": series.quantile(0.99, interpolation="higher"),
        "max": series.max(),
    }


def write_github_summary(rows):
    summary_path = environ.get("GITHUB_STEP_SUMMARY")
    if not summary_path or not rows:
        return

    lines = [
        "## SPK Validation Summary (ANISE vs. SPICE)",
        "",
        "| Dataset | Component | Count | Min | Q25 | Mean | Median | Q75 | Q99 | Max |",
        "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for dataset, label, stats in rows:
        lines.append(
            f"| `{dataset}` | {label} | {stats['count']} "
            f"| `{stats['min']:.3e}` | `{stats['q25']:.3e}` | `{stats['mean']:.3e}` "
            f"| `{stats['median']:.3e}` | `{stats['q75']:.3e}` | `{stats['q99']:.3e}` "
            f"| `{stats['max']:.3e}` |"
        )
    lines.append("")

    with open(summary_path, "a", encoding="utf-8") as f:
        f.write("\n".join(lines))


if __name__ == '__main__':

    target_folder = join(abspath(dirname(__file__)), '..', '..', '..', 'target')

    plotted_anything = False
    summary_rows = []

    for filename in sorted(glob(f"{target_folder}/spk-type*.parquet")):

        # Load the parquet file
        df = pd.read_parquet(filename)

        name = basename(filename)
        dataset = name[:-len(".parquet")] if name.endswith(".parquet") else name

        for kind, unit, columns in [("Position", "km", ["X", "Y", "Z"]),
                                    ("Velocity", "km/s", ["VX", "VY", "VZ"])]:

            print(f"== {kind} {name} ==")

            subset = df.loc[df.component.isin(columns)]

            print(subset.describe())
            summary_rows.append(
                (dataset, f"{kind} ({unit})", summarize_abs_diff(subset["Absolute difference"]))
            )

            plt = px.scatter(subset,
                             x='ET Epoch (s)',
                             y='Absolute difference',
                             color='source frame',
                             title=f"Validation of {name} for {kind}")

            plt.write_html(
                f"{target_folder}/validation-plot-{kind}-{name}.html")
            if not is_on_github_actions():
                plt.show()
            plotted_anything = True

        summary_rows.append(
            (dataset, "Overall", summarize_abs_diff(df["Absolute difference"]))
        )

        # Plot all components together
        plt = px.scatter(df,
                         x='ET Epoch (s)',
                         y='Absolute difference',
                         color='component',
                         title=f"Validation of {name} (overall)")
        plt.write_html(f"{target_folder}/validation-plot-{name}.html")
        if not is_on_github_actions():
            plt.show()
        plotted_anything = True

    write_github_summary(summary_rows)
    assert plotted_anything, "did not plot anything"

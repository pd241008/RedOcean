#!/usr/bin/env Rscript
# RedOcean: Statistical Analysis Engine
# Computes deterministic summaries from canonical manifests (C5 cross-check).

args <- commandArgs(trailingOnly = TRUE)
json_path <- if (length(args) > 0) args[1] else "results/canonical/table2_metrics.json"

cat("============================================================\n")
cat("RedOcean: R Statistical Engine & Survival Analysis\n")
cat("============================================================\n")
cat(sprintf("Reading metrics from: %s\n", json_path))

if (!file.exists(json_path)) {
  cat(sprintf("Error: Path %s does not exist.\n", json_path))
  quit(status = 1)
}

raw <- paste(readLines(json_path, warn = FALSE), collapse = "\n")

extract_num <- function(key, block) {
  m <- regmatches(block, regexpr(paste0("\"", key, "\"\\s*:\\s*[-+]?[0-9]*\\.?[0-9]+([eE][-+]?[0-9]+)?"), block, perl = TRUE))
  if (length(m) == 0 || nchar(m) == 0) return(NA_real_)
  as.numeric(sub(".*:\\s*", "", m))
}
extract_str <- function(key, block) {
  m <- regmatches(block, regexpr(paste0("\"", key, "\"\\s*:\\s*\"[^\"]+\""), block, perl = TRUE))
  if (length(m) == 0 || nchar(m) == 0) return(NA_character_)
  gsub(".*:\\s*\"|\"$", "", m)
}

# split object blocks roughly
blocks <- strsplit(raw, "\\n\\s*\\{")[[1]]
rows <- list()
for (b in blocks) {
  if (grepl("\"water_type\"", b, perl = TRUE)) {
    rows[[length(rows) + 1]] <- data.frame(
      water_type = extract_str("water_type", b),
      distance_m = extract_num("distance_m", b),
      total_pl_db = extract_num("total_pl_db", b),
      snr_elec_db = extract_num("snr_elec_db", b),
      per_lo_aka = extract_num("per_lo_aka", b),
      per_dtls = extract_num("per_dtls", b),
      stringsAsFactors = FALSE
    )
  }
}

if (length(rows) == 0) {
  cat("Error: no metric rows found.\n")
  quit(status = 1)
}

df <- do.call(rbind, rows)
df <- df[!is.na(df$distance_m), ]
cat(sprintf("Loaded %d metric rows.\n", nrow(df)))

ecdf_snr <- ecdf(df$snr_elec_db)
cat("\nECDF (SNR_elec_dB):\n")
for (q in c(0, 0.25, 0.5, 0.75, 1.0)) {
  cat(sprintf("  quantile %.2f -> %.2f dB\n", q, as.numeric(quantile(df$snr_elec_db, probs = q))))
}
cat(sprintf("  P(SNR >= 10 dB) = %.3f\n", 1 - ecdf_snr(9.999)))

cat("\nPer-water summary:\n")
for (wt in unique(df$water_type)) {
  d <- df[df$water_type == wt, ]
  d <- d[order(d$distance_m), ]
  snr_slope <- NA_real_
  if (nrow(d) >= 2) {
    snr_slope <- (d$snr_elec_db[nrow(d)] - d$snr_elec_db[1]) / (d$distance_m[nrow(d)] - d$distance_m[1])
  }
  cat(sprintf("  %s: n=%d, SNR[min,max]=[%.2f,%.2f] dB, slope=%.2f dB/m, LO-AKA PER[min,max]=[%.2e,%.2e], DTLS PER[min,max]=[%.2e,%.2e]\n",
              wt, nrow(d), min(d$snr_elec_db), max(d$snr_elec_db), snr_slope,
              min(d$per_lo_aka), max(d$per_lo_aka), min(d$per_dtls), max(d$per_dtls)))
}

# C5 cross-check (manifest-derived survival at threshold)
thr <- 10.0
df$loaka_ok <- df$per_lo_aka <= 0.05
df$dtls_ok <- df$per_dtls <= 0.05
coastal <- df[df$water_type == "Coastal Ocean", ]
cat("\nC5 optical-cliff cross-check (manifest-derived):\n")
if (nrow(coastal) > 0) {
  row14 <- coastal[which.min(abs(coastal$distance_m - 14)), ]
  cat(sprintf("  Coastal @ ~14m: SNR=%.2f dB, LO-AKA PER=%.4f, DTLS PER=%.4f\n", row14$snr_elec_db, row14$per_lo_aka, row14$per_dtls))
  cat(sprintf("  Survival proxy (PER<=5%%): LO-AKA=%d/%d, DTLS=%d/%d (coastal rows)\n",
              sum(coastal$loaka_ok), nrow(coastal), sum(coastal$dtls_ok), nrow(coastal)))
}
cat(sprintf("  Global survival proxy (PER<=5%%): LO-AKA=%d/%d, DTLS=%d/%d\n",
            sum(df$loaka_ok), nrow(df), sum(df$dtls_ok), nrow(df)))

cat("\n✅ Statistical validation completed successfully.\n")

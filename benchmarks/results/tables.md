Milliseconds, the median of the rounds. In brackets the lowest and highest round.

| App | Action | GPUI web | GPUI cached web | RustyUI web | React |
| --- | --- | --- | --- | --- | --- |
| todo | open | 4.75 (4.53-4.97) | 4.84 (4.39-5.30) | 4.56 (3.96-4.69) | 2.78 (2.57-2.87) |
| todo | toggle one | 1.58 (1.30-1.69) | 0.68 (0.64-0.71) | 1.52 (1.40-1.63) | 1.18 (0.96-1.33) |
| todo | add or delete one | 0.91 (0.89-0.91) | 1.04 (0.99-1.21) | 1.33 (1.32-1.35) | 1.89 (1.57-1.92) |
| todo | switch filter | 0.94 (0.93-0.96) | 1.04 (0.98-1.06) | 1.23 (1.22-1.25) | 1.95 (1.90-1.97) |
| board | open | 48.0 (42.7-50.0) | 49.3 (48.6-50.6) | 37.6 (36.0-39.2) | 46.9 (46.5-47.2) |
| board | edit one card | 15.1 (13.6-16.8) | 2.36 (2.31-2.41) | 13.7 (12.6-15.3) | 7.71 (7.64-7.93) |
| board | move one card | 14.9 (13.4-16.6) | 6.65 (6.51-6.95) | 17.9 (15.1-18.9) | 11.8 (11.7-12.2) |
| board | filter cards | 22.7 (20.5-24.9) | 25.2 (24.1-26.9) | 22.7 (20.5-23.6) | 26.4 (25.1-27.0) |
| trading | open | 10.7 (9.47-10.9) | 11.0 (9.74-11.2) | 9.38 (9.14-10.5) | 9.10 (8.79-9.30) |
| trading | live price tick | 5.19 (5.16-5.26) | 4.74 (4.69-4.84) | 4.97 (4.94-5.03) | 6.75 (6.27-6.78) |
| trading | sort 10,000 rows | 4.28 (4.25-4.35) | 3.55 (3.37-3.56) | 6.46 (6.43-6.56) | 7.54 (7.25-7.59) |
| trading | scroll table | 2.96 (2.92-2.97) | 2.30 (2.18-2.31) | 3.62 (3.56-4.21) | 2.97 (2.54-3.02) | 

| App | Action | GPUI desktop | GPUI cached desktop | RustyUI desktop |
| --- | --- | --- | --- | --- |
| todo | open | 1.56 (1.52-1.59) | 1.57 (1.56-1.61) | 1.47 (1.42-1.49) |
| todo | toggle one | 0.62 (0.61-0.63) | 0.21 (0.21-0.22) | 0.69 (0.67-0.81) |
| todo | add or delete one | 0.66 (0.63-0.67) | 0.70 (0.69-0.70) | 0.91 (0.89-1.09) |
| todo | switch filter | 0.72 (0.70-0.73) | 0.76 (0.73-0.81) | 0.92 (0.89-1.04) |
| board | open | 43.0 (41.7-46.6) | 45.9 (36.5-47.6) | 33.2 (29.8-36.1) |
| board | edit one card | 15.3 (14.1-17.0) | 2.19 (2.13-2.23) | 12.2 (11.4-15.5) |
| board | move one card | 16.5 (13.6-16.5) | 6.41 (6.20-6.73) | 15.3 (14.7-15.7) |
| board | filter cards | 22.3 (20.7-23.8) | 24.3 (21.0-25.3) | 18.3 (18.0-18.7) |
| trading | open | 5.99 (5.84-6.00) | 5.62 (5.49-5.63) | 7.36 (7.33-7.46) |
| trading | live price tick | 4.26 (4.19-4.26) | 3.95 (3.82-4.00) | 3.81 (3.78-3.95) |
| trading | sort 10,000 rows | 3.80 (3.79-3.82) | 3.20 (3.14-3.24) | 6.49 (6.43-6.72) |
| trading | scroll table | 2.49 (2.45-2.53) | 1.91 (1.88-1.94) | 2.67 (2.65-2.74) | 

95th percentile, milliseconds.

| App | Action | GPUI web | GPUI cached web | RustyUI web | React | GPUI desktop | GPUI cached desktop | RustyUI desktop |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| todo | open | 6.83 | 7.94 | 6.77 | 2.99 | 1.63 | 1.66 | 1.52 |
| todo | toggle one | 3.56 | 1.27 | 3.42 | 1.29 | 0.67 | 0.28 | 0.74 |
| todo | add or delete one | 1.56 | 2.48 | 1.64 | 2.18 | 0.73 | 0.76 | 0.97 |
| todo | switch filter | 1.26 | 1.41 | 1.52 | 2.48 | 0.96 | 1.01 | 1.12 |
| board | open | 52.4 | 50.1 | 40.4 | 67.9 | 47.2 | 47.7 | 35.7 |
| board | edit one card | 16.1 | 2.46 | 14.9 | 8.21 | 17.0 | 2.27 | 13.1 |
| board | move one card | 15.9 | 6.88 | 20.0 | 12.6 | 18.9 | 6.67 | 17.4 |
| board | filter cards | 41.8 | 45.6 | 38.3 | 41.9 | 40.7 | 41.5 | 31.5 |
| trading | open | 17.5 | 17.4 | 22.4 | 10.6 | 6.07 | 5.70 | 7.46 |
| trading | live price tick | 5.40 | 4.90 | 5.68 | 7.67 | 4.36 | 4.02 | 3.87 |
| trading | sort 10,000 rows | 4.50 | 3.70 | 6.82 | 8.44 | 4.18 | 3.58 | 6.95 |
| trading | scroll table | 3.01 | 2.36 | 3.77 | 3.20 | 2.55 | 1.95 | 2.75 | 

How many times slower than another. Below 1 is faster.

| App | Action | RustyUI / GPUI, desktop | RustyUI / GPUI, web | GPUI web / React | GPUI cached web / React | RustyUI web / React | RustyUI desktop / React | GPUI web / desktop | RustyUI web / desktop |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| todo | open | 0.94 | 0.96 | 1.71 | 1.74 | 1.64 | 0.53 | 3.04 | 3.10 |
| todo | toggle one | 1.11 | 0.96 | 1.34 | 0.58 | 1.29 | 0.58 | 2.55 | 2.20 |
| todo | add or delete one | 1.38 | 1.46 | 0.48 | 0.55 | 0.70 | 0.48 | 1.38 | 1.46 |
| todo | switch filter | 1.28 | 1.31 | 0.48 | 0.53 | 0.63 | 0.47 | 1.31 | 1.34 |
| board | open | 0.77 | 0.78 | 1.02 | 1.05 | 0.80 | 0.71 | 1.12 | 1.13 |
| board | edit one card | 0.80 | 0.91 | 1.96 | 0.31 | 1.78 | 1.58 | 0.98 | 1.13 |
| board | move one card | 0.93 | 1.20 | 1.26 | 0.56 | 1.51 | 1.30 | 0.91 | 1.17 |
| board | filter cards | 0.82 | 1.00 | 0.86 | 0.95 | 0.86 | 0.69 | 1.02 | 1.24 |
| trading | open | 1.23 | 0.87 | 1.18 | 1.21 | 1.03 | 0.81 | 1.79 | 1.27 |
| trading | live price tick | 0.89 | 0.96 | 0.77 | 0.70 | 0.74 | 0.56 | 1.22 | 1.30 |
| trading | sort 10,000 rows | 1.71 | 1.51 | 0.57 | 0.47 | 0.86 | 0.86 | 1.13 | 1.00 |
| trading | scroll table | 1.07 | 1.22 | 1.00 | 0.77 | 1.22 | 0.90 | 1.19 | 1.36 |
| **All** | geometric mean | 1.05 | 1.07 | 0.96 | 0.71 | 1.03 | 0.73 | 1.37 | 1.40 | 

|  | GPUI desktop | RustyUI desktop | GPUI web | RustyUI web | React |
| --- | --- | --- | --- | --- | --- |
| Size, MB | 29.40 | 33.69 | 11.37 | 13.38 | 0.27 |
| Size with gzip, MB | 11.66 | 13.52 | 4.26 | 5.04 | 0.08 |
| First frame of todo, ms | 151 | 153 | 402 | 443 | 46 |
| Memory of todo, MB | 143 | 144 | 581 | 578 | 369 |
| First frame of board, ms | 199 | 192 | 575 | 591 | 110 |
| Memory of board, MB | 191 | 181 | 601 | 601 | 417 |
| First frame of trading, ms | 159 | 162 | 411 | 464 | 64 |
| Memory of trading, MB | 149 | 152 | 583 | 582 | 378 | 

An empty page in the same browser: 339 MB.

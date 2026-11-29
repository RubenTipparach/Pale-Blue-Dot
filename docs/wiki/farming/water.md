# Water for crops

<!-- Written by tools/wiki/farm_water.py from assets/config/farming.ron. Do not edit: change the file and run the script. -->

Crops need water to grow. Each tilled cell under a crop holds some
water, from dry (0%) to waterlogged (100%). It dries out over time,
and the crop grows at a speed set by how wet it is. The game does not
show the numbers; they are all here.

A game day is 24 game hours, 48 minutes of play.

## How fast it grows

Speed 1 is the crop's listed days to ripe. Between two rows the speed
runs in a straight line.

| Water | Speed |
| ---: | ---: |
| 0% | 0 |
| 15% | 0.6 |
| 35% | 1 |
| 55% | 1.5 |
| 75% | 1.5 |
| 90% | 0.7 |
| 100% | 0.4 |

Best at 55% to 75%. Dry soil grows nothing;
too much water slows it again.

## How fast soil dries

| Climate | Water lost a game day |
| --- | ---: |
| Cold | 35% |
| Temperate | 50% |
| Hot | 75% |

## Watering

| Source | Water |
| --- | ---: |
| A new sowing starts at | 40% |
| Water bucket (F), a tenth of the bucket | +30% |
| Rain, a game hour at full strength | +8% |
| Noria flume or aqueduct outlet, while water runs | never below 65% |
| Sea water, from the bucket or a channel | nothing |

Water never goes past 100%. Rain only counts where it falls on open
sky, near a player: a field nobody is near dries but gets no rain.
A flume or an aqueduct keeps a far field watered.

## Dry crops

A crop at 0% stops growing and has 24 game hours
before it withers. Water it before then and it grows on from where it
stopped. A withered crop never grows again; F clears it and gives
1 seed back. A ripe crop does not wither.

## Saves from before

A crop planted before crops needed water is where it was when the
world opens, and reads as watered to 65% from then.

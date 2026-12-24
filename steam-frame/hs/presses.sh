# From an empty save into a level by scripted presses and --stage (times are game frames, so they
# do not depend on speed). The pointer is let go after the file select, so the controller's works.
# The level is up at about frame 4200 (70 s at 60 a second). Runs with presses are silent without
# --sound.
TO_LEVEL="--press A@f530 --press B@f530 --press LEFT@f770 --press RIGHT@f830 --press A@f890 --press RIGHT@f1070 \
--press A@f1130 --point -0.55,-0.33@f1380 --press A@f1440 --point 0.28,0.6@f1500 --press A@f1560 --point 0.5,0.78@f1800 \
--press A@f1860 --point off@f1950 --press A@f2300 --press A@f2600 --press A@f2900 --press A@f3200"
TEST_LEVEL=StarCreekGalaxy:1

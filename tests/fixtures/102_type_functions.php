<?php
// Test Batch 6: Type & misc functions

// gettype
echo gettype(42);
echo gettype("hello");
echo gettype(3.14);
echo gettype(true);
echo gettype(null);
echo gettype([1,2]);
echo "|";

// is_* type checks
if (is_int(42)) { echo "y"; } else { echo "n"; }
if (is_string("hi")) { echo "y"; } else { echo "n"; }
if (is_float(3.14)) { echo "y"; } else { echo "n"; }
if (is_bool(true)) { echo "y"; } else { echo "n"; }
if (is_null(null)) { echo "y"; } else { echo "n"; }
if (is_array([1])) { echo "y"; } else { echo "n"; }
if (is_numeric("42")) { echo "y"; } else { echo "n"; }
if (is_numeric("abc")) { echo "y"; } else { echo "n"; }
echo "|";

// Type casting functions
echo strval(42);
echo intval("123");
echo floatval("3.14");
if (boolval(1)) { echo "t"; } else { echo "f"; }
if (boolval(0)) { echo "t"; } else { echo "f"; }
echo "|";

// Math functions
echo floor(4.7);
echo ceil(4.2);
echo round(4.567, 2);
echo sqrt(16);
echo "|";

// str_getcsv
$csv = str_getcsv("a,b,c");
echo count($csv);
echo $csv[0];
echo $csv[2];
echo "|";

// array_count_values
$counts = array_count_values(["a", "b", "a", "c", "b", "a"]);
echo $counts["a"];
echo $counts["b"];
echo $counts["c"];
echo "|";

// var_dump returns formatted string in RPHP
$d = var_dump(42);
echo strlen($d);
echo "|";

// print_r
$p = print_r("hello");
echo $p;

echo "|DONE";

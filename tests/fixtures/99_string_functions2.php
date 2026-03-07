<?php
// Test Batch 3: String functions

// str_contains, str_starts_with, str_ends_with
if (str_contains("hello world", "world")) { echo "y"; } else { echo "n"; }
if (str_contains("hello world", "xyz")) { echo "y"; } else { echo "n"; }
if (str_starts_with("hello", "hel")) { echo "y"; } else { echo "n"; }
if (str_ends_with("hello", "llo")) { echo "y"; } else { echo "n"; }
echo "|";

// str_repeat
echo str_repeat("ab", 3);
echo "|";

// str_pad
echo str_pad("5", 3, "0", 0);
echo str_pad("hi", 5);
echo "|";

// str_split
$parts = str_split("hello", 2);
echo count($parts);
echo $parts[0];
echo $parts[2];
echo "|";

// ucfirst, lcfirst
echo ucfirst("hello");
echo lcfirst("Hello");
echo "|";

// ltrim, rtrim
echo ltrim("  hi");
echo rtrim("hi  ");
echo "|";

// nl2br - test without actual newline to avoid breaking test runner
$nlresult = nl2br("a\nb");
echo strlen($nlresult);
echo "|";

// number_format
echo number_format(1234567.891, 2, ".", ",");
echo "|";

// substr_count
echo substr_count("hello world hello", "hello");
echo "|";

// str_word_count
echo str_word_count("hello beautiful world");
echo "|";

// ord, chr
echo ord("A");
echo chr(66);
echo "|";

// sha1
echo sha1("abc");
echo "|";

// base64 roundtrip
$encoded = base64_encode("Hello World");
echo $encoded;
echo "|";
echo base64_decode($encoded);
echo "|";

// urlencode, urldecode
echo urlencode("hello world&foo=bar");
echo "|";
echo urldecode("hello+world%26foo%3Dbar");

echo "|DONE";

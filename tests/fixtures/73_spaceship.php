<?php
// Test spaceship operator <=>

// Integer comparisons
echo 1 <=> 2;    // -1
echo 2 <=> 1;    // 1
echo 1 <=> 1;    // 0

// String comparisons
echo "a" <=> "b";  // -1
echo "b" <=> "a";  // 1
echo "a" <=> "a";  // 0

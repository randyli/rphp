<?php

// Test basic pure enum
enum Status {
    case Pending;
    case Active;
    case Inactive;
}

// Access enum cases and check their names
$s = Status::Pending;
echo $s->name;
$s = Status::Active;
echo $s->name;
$s = Status::Inactive;
echo $s->name;

// Test backed enum
enum Color: string {
    case Red = 'red';
    case Green = 'green';
    case Blue = 'blue';
}

// Backed enum case with name and value
$c = Color::Red;
echo $c->name;
echo $c->value;
$c = Color::Green;
echo $c->name;
echo $c->value;
$c = Color::Blue;
echo $c->name;
echo $c->value;

// Int backed enum
enum Priority: int {
    case Low = 1;
    case Medium = 5;
    case High = 10;
}

$p = Priority::High;
echo $p->name;
echo $p->value;

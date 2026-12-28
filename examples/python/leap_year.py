import calendar

from common import Rejected


def _check_year(year):
    if not 1 <= year <= 9999:
        raise Rejected


def leap_year(year):
    _check_year(year)
    return calendar.isleap(year)


def days_in_month(year, month):
    _check_year(year)
    if not 1 <= month <= 12:
        raise Rejected
    # The standard library's calendar, where the spec spells the rule out.
    return calendar.monthrange(year, month)[1]
